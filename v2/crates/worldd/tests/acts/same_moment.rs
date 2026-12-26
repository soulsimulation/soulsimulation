//! Souls who set something down in one moment: each is planned on a world without the others' things, so the one written
//! second is planned again on the world as it is by then where the two meet. In lockstep, the asks arriving at one tick.
use super::*;

/// How wide and deep a mug is, mm.
const MUG: i64 = 90;

fn table() -> Id {
    id(40)
}

fn mugs() -> [Id; 3] {
    [id(41), id(42), id(43)]
}

fn walkers() -> [Id; 3] {
    [w1(), w2(), id(44)]
}

/// Where the table is.
fn spot() -> Vec3 {
    Vec3::new(-54_000_000, 0, 40_000_000)
}

/// Where walker `k` stands: the first two a metre apart on one side of the table, the third on the other.
fn stand(k: usize) -> Vec3 {
    let (dx, dz) = [(-500_000, 800_000), (500_000, 800_000), (0, -800_000)][k];
    Vec3::new(spot().x + dx, 0, spot().z + dz)
}

/// The first `souls` walkers, each with a mug in the hand, at a table 700 mm high whose top is `top` mm and has one place
/// in its middle.
fn at_a_table(top: [u64; 2], souls: usize) -> Replica {
    table_with(top, souls, false)
}

/// [`at_a_table`], the first walker's mug standing in the middle of the table when it is `down`.
fn table_with(top: [u64; 2], souls: usize, down: bool) -> Replica {
    table_of(top, souls, (down, false))
}

/// [`table_with`], walkers going round each mug as round any solid thing when they are `solid`.
fn table_of(top: [u64; 2], souls: usize, (down, solid): (bool, bool)) -> Replica {
    table_and(top, souls, down, |_| solid)
}

/// The same, each mug one that walkers go round when it is `solid`.
fn table_and([w, d]: [u64; 2], souls: usize, down: bool, solid: impl Fn(usize) -> bool) -> Replica {
    let g = ground();
    let mut all = built();
    if souls > 2 {
        all.push(create(walkers()[2], WALKER, g, stand(2)));
    }
    for (_, c) in &mut all {
        if let Change::Create { node, pose, .. } = c
            && let Some(k) = walkers().iter().position(|who| who == node)
        {
            pose.position = stand(k);
        }
    }
    let rows = |row: &[u64]| {
        let row = row.iter().map(|v| Value::Uint(*v)).collect();
        Value::Array(vec![Value::Array(row)])
    };
    let mut high = create(table(), RACK, g, spot());
    if let Change::Create { fields, .. } = &mut high.1 {
        let solids = rows(&[0, 0, w / 2, d / 2, 0, 0, 700]);
        fields.insert(sim::ground::scene::F_SOLIDS, solids);
        fields.insert(sim::ground::scene::F_SLOTS, rows(&[1, 0, 700, 0]));
    }
    all.push(high);
    for (k, (mug, who)) in mugs().into_iter().zip(walkers()).take(souls).enumerate() {
        if down && mug == mugs()[0] {
            let at = Vec3::new(spot().x, 700_000, spot().z);
            let (on, mut change) = create(mug, VESSEL, g, at);
            if let Change::Create { pose, .. } = &mut change {
                pose.support = Support::Surface {
                    surface: table(),
                    height: 0,
                };
            }
            all.push((on, change));
            continue;
        }
        let (on, mut change) = create(mug, VESSEL, who, Vec3::ZERO);
        if let Change::Create { pose, fields, .. } = &mut change {
            pose.frame.slot = Some(1);
            pose.support = Support::Slot;
            let half = MUG as u64 / 2;
            let solids = solid(k).then(|| rows(&[0, 0, half, half, 0, 0, 120]));
            fields.extend(solids.map(|s| (sim::ground::scene::F_SOLIDS, s)));
        }
        all.push((on, change));
    }
    world_of(zone_place(), all)
}

/// The test world's entries, a vessel's stating how large it is, and a table's with a place in the middle of its top and
/// a form that puts what the actor holds there, at once or 0.3 s later.
fn with_mugs() -> Json {
    let mug = format!(
        r#"{{ "format": "souls-entry/1", "kind": "{VESSEL}", "owner": "thing",
      "points": {{ "grip": {{ "role": "grip", "at_mm": [0, 100, 0] }} }},
      "geometry": {{ "bounds_mm": [{MUG}, 120, {MUG}] }}, "motion": {{ "how": "one_hand" }},
      "forms": {{ "take": {{ "who": "anyone", "starts": "act", "needs": [{{ "need": "hand", "free": true }}], "steps": [],
        "effects": [{{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }}] }} }} }}"#
    );
    let lay = r#"{ "who": "anyone", "starts": "act",
        "takes": { "item": { "type": "thing", "select": { "of": "things", "in": "held", "anchor": "me",
          "order": "nearest", "rank": 1 } } },
        "needs": [{ "need": "held_by_actor", "thing": { "arg": "item" } }], "steps": [],
        "effects": [{ "change": "reparent", "what": { "arg": "item" }, "into": "top", "event": "laid" }] }"#;
    let slowly = lay.replace(
        r#""steps": []"#,
        r#""steps": [{ "step": "wait", "us": 300000 }]"#,
    );
    let high = format!(
        r#"{{ "format": "souls-entry/1", "kind": "{RACK}", "owner": "thing",
      "slots": {{ "top": {{ "admits": "thing", "at_mm": [0, 700, 0] }} }},
      "forms": {{ "lay": {lay}, "lay_slowly": {slowly} }} }}"#
    );
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    all.retain(|(kind, _)| kind != VESSEL && kind != RACK);
    all.push((VESSEL.into(), parse(&mug).unwrap()));
    all.push((RACK.into(), parse(&high).unwrap()));
    Json::Obj(all)
}

/// What a Soul does with its mug, at tick 1 where it says none.
#[derive(Clone, Copy)]
enum Does {
    /// Sets it down on the table.
    On,
    /// Sets it down where the Soul stands.
    Here,
    /// Sets it down on the table, at this tick.
    OnAt(i64),
    /// Sets it down where the Soul stands, at this tick.
    HereAt(i64),
    /// Puts it into the place in the middle of the table's top, 0.3 s after this tick.
    LayAt(i64),
}

/// How the acts ended.
struct Ended {
    /// Each one's answer, or its refusal's name.
    answers: Vec<Result<(), String>>,
    /// The words of the refusals, in their order.
    words: Vec<String>,
    /// Whose hand each mug is in, if any.
    held: Vec<Option<Id>>,
    /// Where each mug is in the root's frame, mm.
    at: Vec<Vec3>,
    /// The world time at which the last thing about each mug was written.
    written: Vec<Option<i64>>,
}

/// Whether two mugs, each where [`Ended::at`] says, stand clear of each other on the plan.
fn clear(a: Vec3, b: Vec3) -> bool {
    (a.x - b.x).abs() >= MUG || (a.z - b.z).abs() >= MUG
}

/// A world of [`at_a_table`]'s bodies and rules.
fn set_up(souls: usize) -> Config {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, g) = town();
        let frame = Frame {
            node: g,
            slot: None,
        };
        let third = town.surfaces[&g].place(walkers()[2], frame, stand(2), Quat::IDENTITY)?;
        let mut b = bodies_on(town, g, [(g, stand(0)), (g, stand(1))])?;
        if souls > 2 {
            b.add_body(humanoid(), third)?;
        }
        Ok(b)
    }));
    let mut rules = tree_rules();
    rules.souls.extend(walkers().into_iter().take(souls));
    cfg.engine = Some((rules, Vec::new()));
    cfg
}

/// Whose hand each of the first `souls` mugs is in, if any, and where it is in the root's frame, mm.
fn mugs_in(now: &Replica, souls: usize) -> (Vec<Option<Id>>, Vec<Vec3>) {
    let t = now.tree();
    mugs()[..souls]
        .iter()
        .map(|mug| {
            let x = sim::ground::scene::xform_to(t, t.handle(*mug).unwrap(), t.root());
            let p = x.map(|x| x.pos).unwrap_or(Vec3::ZERO);
            let holder = parent(now, *mug).0.filter(|p| walkers().contains(p));
            (holder, Vec3::new(p.x / 1000, p.y / 1000, p.z / 1000))
        })
        .unzip()
}

/// When the last entry about `mug` was written.
fn written_at(run: &Run, mug: Id) -> Option<i64> {
    let log = run.store.0.lock().unwrap().bytes.clone();
    let records = recover(&log).unwrap().records;
    let parts = records.iter().filter(|r| !sim::recorder::is_input(r));
    let effects = parts.flat_map(|r| Part::read(r).unwrap().effects);
    let its = effects.filter(|e| e.envelope.node == mug);
    its.map(|e| e.envelope.at).max()
}

/// Each Soul does as `does` says at a table of top `top`, in a world set up by `with`.
fn acted(top: [u64; 2], does: &[Does], with: impl FnOnce(&mut Config)) -> Ended {
    acted_in(&at_a_table(top, does.len()), does, with)
}

/// The same in the world `made`.
fn acted_in(made: &Replica, does: &[Does], with: impl FnOnce(&mut Config)) -> Ended {
    let mut cfg = set_up(does.len());
    cfg.lockstep = true;
    with(&mut cfg);
    let kinds = Rules {
        kinds: with_mugs().into(),
        moves: Json::Obj(Vec::new()),
    };
    let store = Mem::with(Vec::new());
    let world = answers::start(made.frozen(), kinds, store.clone(), cfg).expect("the world starts");
    let run = Run {
        world,
        store,
        path: std::path::PathBuf::new(),
    };
    let word = |w: &str| (1, Value::Text(name(w)));
    let answers: Vec<_> = walkers()
        .into_iter()
        .zip(mugs())
        .zip(does)
        .map(|((soul, mug), does)| {
            let on = BTreeMap::from([word("place:on"), (2, table().to_value())]);
            let set = "hands:set-down";
            let (tick, verb, thing, args) = match *does {
                Does::On => (1, set, mug, on),
                Does::OnAt(tick) => (tick, set, mug, on),
                Does::Here => (1, set, mug, BTreeMap::from([word("place:here")])),
                Does::HereAt(tick) => (tick, set, mug, BTreeMap::from([word("place:here")])),
                Does::LayAt(tick) => (tick, "test:lay_slowly", table(), BTreeMap::new()),
            };
            let (reply, rx) = std::sync::mpsc::channel();
            let bytes = intent_bytes(soul, 1, verb, Some(thing), args);
            let sent = answers::Event::ArrivalAt { tick, bytes, reply };
            run.world.events.send(sent).unwrap();
            rx
        })
        .collect();
    let (done, ran) = std::sync::mpsc::channel();
    let to = answers::Event::RunTo { tick: 100, done };
    run.world.events.send(to).unwrap();
    ran.recv().unwrap();
    let mut words = Vec::new();
    let got: Vec<_> = answers
        .iter()
        .map(|rx| {
            let mut ends = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
            let end = ends.next().expect("an answer");
            assert!(ends.next().is_none(), "one final answer");
            let got = answer_in(&end).1.map(|_| ());
            if got.is_err() {
                words.push(super::place_on_another::detail_in(&end));
            }
            got
        })
        .collect();
    let (held, at) = mugs_in(&run.replay_on(made.frozen()), does.len());
    let written = mugs().into_iter().take(does.len());
    let written = written.map(|m| written_at(&run, m)).collect();
    run.world.stop();
    println!("[ended] {got:?} {words:?}, {held:?}, {at:?}, {written:?}");
    Ended {
        answers: got,
        words,
        held,
        at,
        written,
    }
}

/// On a table with room both mugs stand, one beside the other. Before, both answers said it was done and the two mugs
/// stood in one spot.
#[test]
fn i10296_two_mugs_set_on_one_table_in_one_moment_stand_beside_each_other() {
    let ended = acted([1200, 700], &[Does::On; 2], |_| {});
    assert_eq!(ended.answers, vec![Ok(()), Ok(())]);
    assert_eq!(ended.held, vec![None, None]);
    let at = ended.at;
    assert!(clear(at[0], at[1]), "one in the other: {at:?}");
}

/// On a top with room for one alone, the first stands there and the second is refused for want of room, and stays in the
/// hand.
#[test]
fn i10296_where_one_has_room_the_second_of_one_moment_stays_in_the_hand() {
    let ended = acted([100, 100], &[Does::On; 2], |_| {});
    let no_room = Err("setdown.no-room".to_owned());
    assert_eq!(ended.answers, vec![Ok(()), no_room]);
    assert_eq!(ended.held, vec![None, Some(w2())]);
}

/// Of three at one spot, each planned again once at most, the third is told to ask again and keeps its mug. Before, it
/// was written where it had been planned last, into the second.
#[test]
fn i10296_past_the_last_plan_a_mug_stays_in_the_hand_and_is_never_put_into_another() {
    let ended = acted([1200, 700], &[Does::On; 3], |cfg| {
        cfg.test_set_down_again(1);
    });
    let taken = Err("setdown.place-taken".to_owned());
    assert_eq!(ended.answers, vec![Ok(()), Ok(()), taken]);
    let words = "others keep putting things down where it would go; next: ask again";
    assert_eq!(ended.words, vec![words]);
    assert_eq!(ended.held, vec![None, None, Some(walkers()[2])]);
    let at = ended.at;
    assert!(clear(at[0], at[1]), "one in the other: {at:?}");
}

/// With room and plans enough all three stand, each clear of the others.
#[test]
fn i10296_three_mugs_of_one_moment_stand_clear_of_each_other() {
    let ended = acted([1200, 700], &[Does::On; 3], |_| {});
    assert_eq!(ended.answers, vec![Ok(()), Ok(()), Ok(())]);
    let at = ended.at;
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        assert!(clear(at[a], at[b]), "{a} in {b}: {at:?}");
    }
}

/// A mug put into the place in the middle of the top while another's spot there is being worked out counts as one set
/// down there does: the other goes beside it. On a running clock, the put written while the plan waits for it.
#[test]
fn i10296_a_mug_set_down_goes_beside_one_put_into_a_place_of_the_top_meanwhile() {
    let made = at_a_table([1200, 700], 2);
    let mut cfg = set_up(2);
    let (planned, plans) = std::sync::mpsc::channel();
    let (laid, wait) = std::sync::mpsc::channel::<()>();
    cfg.test_set_down_planned(move || {
        let _ = planned.send(());
        // Only the first plan waits: the sender is gone by the next.
        let _ = wait.recv();
    });
    let store = Mem::with(Vec::new());
    let (run, mut first, mut second) = serve_world("mugs", made.frozen(), with_mugs(), cfg, store);
    let set = std::thread::spawn(move || {
        let word = Value::Text(name("place:on"));
        let on = p(&[(1, word), (2, table().to_value())]);
        second.act("hands:set-down", Some(mugs()[1]), on)
    });
    let wait = Duration::from_secs(20);
    plans.recv_timeout(wait).expect("the set-down is planned");
    let put = first.act("test:lay", Some(table()), BTreeMap::new());
    drop(laid);
    let set = set.join().expect("the second Soul's answer");
    let again = plans.try_iter().count();
    let (held, at) = mugs_in(&run.replay_on(made.frozen()), 2);
    run.stop();
    println!("[ended] {put:?} {set:?} {again} again, {held:?}, {at:?}");
    assert!(put.is_ok() && set.is_ok());
    assert_eq!(held, vec![None, None]);
    assert!(clear(at[0], at[1]), "one in the other: {at:?}");
    assert_eq!(again, 1, "planned again once");
}

/// #10338: a mug put beside one on the table, which is taken away while the place is being worked out, goes on the table
/// all the same, and never on the ground.
#[test]
fn i10338_the_mug_it_is_put_beside_is_taken_away_meanwhile() {
    let made = table_with([1200, 700], 2, true);
    let mut cfg = set_up(2);
    let (planned, plans) = std::sync::mpsc::channel();
    let (taken, wait) = std::sync::mpsc::channel::<()>();
    cfg.test_set_down_planned(move || {
        let _ = planned.send(());
        let _ = wait.recv();
    });
    let store = Mem::with(Vec::new());
    let (run, mut first, mut second) =
        serve_world("mugs-taken", made.frozen(), with_mugs(), cfg, store);
    let set = std::thread::spawn(move || {
        let word = Value::Text(name("place:next_to"));
        let by = p(&[(1, word), (2, mugs()[0].to_value())]);
        second.act("hands:set-down", Some(mugs()[1]), by)
    });
    let wait = Duration::from_secs(20);
    plans.recv_timeout(wait).expect("the set-down is planned");
    let take = first.act("test:take", Some(mugs()[0]), BTreeMap::new());
    drop(taken);
    let set = set.join().expect("the second Soul's answer");
    let (held, at) = mugs_in(&run.replay_on(made.frozen()), 2);
    run.stop();
    println!("[ended] {take:?} {set:?}, {held:?}, {at:?}");
    assert!(take.is_ok() && set.is_ok());
    assert_eq!(held, vec![Some(w1()), None]);
    assert_eq!(at[1].y, 700, "on the table");
}

/// Two mugs set down a metre apart in one moment are both written as planned: here nothing may be planned again.
#[test]
fn i10296_mugs_that_do_not_meet_are_not_planned_again() {
    let ended = acted([1200, 700], &[Does::Here; 2], |cfg| {
        cfg.test_set_down_again(0);
    });
    assert_eq!(ended.answers, vec![Ok(()), Ok(())]);
    let at = ended.at;
    assert!(clear(at[0], at[1]), "one in the other: {at:?}");
}

/// A plan that fails is answered by name, its mug still in the hand, and the next one is planned as ever.
#[test]
fn i10296_a_failed_plan_is_answered_and_the_next_goes_on() {
    let failed = std::sync::atomic::AtomicBool::new(false);
    let ended = acted([1200, 700], &[Does::On; 2], |cfg| {
        cfg.test_set_down_planned(move || {
            let first = !failed.swap(true, std::sync::atomic::Ordering::Relaxed);
            assert!(!first, "the first plan fails, as the test asks");
        });
    });
    assert_eq!(ended.answers, vec![Err("edit.failed".to_owned()), Ok(())]);
    assert_eq!(ended.held, vec![Some(w1()), None]);
}

/// A mug put into the place in the middle of the top, and another set down there freely, asked at each tick from before
/// the put is asked to past its end: whichever is written first, and in one tick too, the two stand clear of each other.
/// The set-down goes beside; the put is refused where the other's mug lies in its place already. Before, the one set down
/// in the tick in which the put ended stood in the one put there.
#[test]
fn a_mug_set_down_in_the_tick_in_which_an_act_puts_one_there_stands_clear_of_it() {
    let mut told = Vec::new();
    for tick in 1..=30 {
        let does = [Does::LayAt(2), Does::OnAt(tick)];
        let ended = acted([1200, 700], &does, |_| {});
        let (put, at) = (&ended.answers[0], &ended.at);
        println!("[set down asked at {tick}] put {put:?}, at {at:?}");
        told.push((tick, ended));
    }
    let mut beside = 0;
    for (tick, ended) in &told {
        assert_eq!(ended.answers[1], Ok(()), "set down, asked at {tick}");
        assert_eq!(ended.held[1], None, "asked at {tick}");
        match &ended.answers[0] {
            Ok(()) => {
                let at = &ended.at;
                assert!(clear(at[0], at[1]), "asked at {tick}, one in the other");
                beside += 1;
            }
            Err(name) => {
                assert_eq!(name, "place-blocked", "asked at {tick}");
                assert_eq!(ended.held[0], Some(walkers()[0]), "asked at {tick}");
            }
        }
    }
    assert!((1..told.len()).contains(&beside), "both orders: {beside}");
}

/// A table made private to another Soul in the moment a mug is set on it: the mug was planned on a table that was
/// everyone's, is planned again before it is written, and stays in the hand as on one that was private all along. What
/// goes on the ground beside it goes down, and a mug put beside one that stands on the table goes on the ground, as
/// beside one on a table that was private. The rules here let the table hold nothing as a child: what stands on it is in
/// the ground and rests on the table, so only the look at what it rests on finds the marks.
#[test]
fn a_table_made_private_in_the_same_moment_refuses_the_mug() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let creator = id(99);
    let beside = Some(mugs()[0]);
    let ended = [
        ("place:on", Some(table()), 0),
        ("place:here", None, 0),
        ("place:next_to", beside, 1),
    ]
    .map(|(word, by, who)| {
        // The first Soul's mug stands on the table when the second puts its own beside it.
        let made = table_with([1200, 700], 2, who == 1);
        let owner = walkers()[1 - who];
        let mut cfg = set_up(2);
        cfg.lockstep = true;
        cfg.edits = Some(replica::edit::World {
            creator,
            kinds: tree_rules().kinds,
        });
        let kinds = Rules {
            kinds: with_mugs().into(),
            moves: Json::Obj(Vec::new()),
        };
        let store = Mem::with(Vec::new());
        let world = answers::start(made.frozen(), kinds, store.clone(), cfg).expect("it starts");
        let path = std::path::PathBuf::new();
        let run = Run { world, store, path };
        let set = |field, to| replica::edit::Op::Set {
            node: replica::edit::Ref::Node(table()),
            field,
            to,
        };
        let marks = [
            set(F_OWNER, owner.to_value()),
            set(F_ACCESS, Value::Uint(2)),
        ];
        let marks = replica::edit::wire::parameters(&marks);
        let version = run.replay_on(made.frozen()).version();
        let marked = super::place_on_another::edit_bytes((creator, 1), marks, version);
        let mut args = BTreeMap::from([(1, Value::Text(name(word)))]);
        args.extend(by.map(|by| (2, by.to_value())));
        let put = intent_bytes(walkers()[who], 1, "hands:set-down", Some(mugs()[who]), args);
        let sent = [marked, put].map(|bytes| {
            let (reply, rx) = std::sync::mpsc::channel();
            let sent = answers::Event::ArrivalAt {
                tick: 1,
                bytes,
                reply,
            };
            run.world.events.send(sent).unwrap();
            rx
        });
        let (done, ran) = std::sync::mpsc::channel();
        let to = answers::Event::RunTo { tick: 100, done };
        run.world.events.send(to).unwrap();
        ran.recv().unwrap();
        let [marked, put] = sent.map(|rx| {
            let end = rx.try_iter().find(|f| answers::progress_of(f).is_none());
            let end = end.expect("an answer");
            answer_in(&end)
                .1
                .map(|_| ())
                .map_err(|e| (e, super::place_on_another::detail_in(&end)))
        });
        let (held, at) = mugs_in(&run.replay_on(made.frozen()), 2);
        run.world.stop();
        println!("[ended] {word}: {marked:?} {put:?} {held:?} {at:?}");
        assert_eq!(marked, Ok(()), "the creator's marks");
        (put, held[who], at[who])
    });
    let [(on, stays, _), (here, down, _), (by, stood, at)] = ended;
    let (why, says) = on.expect_err("on a table that is another's alone by then");
    assert_eq!(why, "object.private", "{says}");
    assert_eq!(stays, Some(w1()), "in the hand");
    assert_eq!((here, down), (Ok(()), None));
    assert_eq!(
        (by, stood, at.y),
        (Ok(()), None, 0),
        "on the ground: {at:?}"
    );
}

/// #10418: the same of two that walkers go round, so each makes them a new map in its turn. One set down where another
/// waits to be put goes behind it in the line, and beside it on the table. Before, it was planned again ahead of it each
/// time, on a table without it, until it was told that others keep putting things down there.
#[test]
fn i10418_what_is_set_down_where_one_waits_to_be_put_goes_after_it() {
    let table = table_of([1200, 700], 2, (false, true));
    let mut beside = 0;
    for tick in 1..=20 {
        let does = [Does::LayAt(2), Does::OnAt(tick)];
        // Planned again once for what waits, and once for what is written meanwhile.
        let ended = acted_in(&table, &does, |cfg| cfg.test_set_down_again(3));
        println!(
            "[set down asked at {tick}] {:?} {:?}",
            ended.answers, ended.words
        );
        assert_eq!(ended.answers[1], Ok(()), "set down, asked at {tick}");
        assert_eq!(ended.held[1], None, "asked at {tick}");
        if ended.answers[0].is_ok() {
            let at = &ended.at;
            assert!(clear(at[0], at[1]), "asked at {tick}, one in the other");
            beside += 1;
        }
    }
    assert!(beside > 0, "the put is written first in some");
}

/// #10418: three things that walkers go round, set on one table in one moment: one map is made for all, and they are
/// written in one tick, each clear of the others, the same in every run. Before, each waited for the one before it.
#[test]
fn i10418_what_many_set_down_in_one_moment_is_written_in_one_tick() {
    let table = table_of([1200, 700], 3, (false, true));
    let runs = [(); 2].map(|()| {
        // One planned again would be refused here.
        let ended = acted_in(&table, &[Does::On; 3], |cfg| cfg.test_set_down_again(0));
        assert_eq!(ended.answers, vec![Ok(()), Ok(()), Ok(())]);
        assert_eq!(ended.held, vec![None, None, None]);
        let at = &ended.at;
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            assert!(clear(at[a], at[b]), "{a} in {b}: {at:?}");
        }
        let first = ended.written[0];
        assert!(first.is_some(), "written");
        assert_eq!(ended.written, vec![first; 3], "in one tick");
        (ended.at, ended.written)
    });
    assert_eq!(runs[0], runs[1]);
}

/// #10418: of three in one moment the second has no room: it is refused by name and stays in the hand, and the others
/// are written together all the same.
#[test]
fn i10418_one_refused_in_the_middle_holds_up_none_of_the_others() {
    let table = table_of([100, 100], 3, (false, true));
    let does = [Does::On, Does::On, Does::Here];
    let ended = acted_in(&table, &does, |cfg| cfg.test_set_down_again(0));
    let no_room = Err("setdown.no-room".to_owned());
    assert_eq!(ended.answers, vec![Ok(()), no_room, Ok(())]);
    assert_eq!(ended.held, vec![None, Some(w2()), None]);
    assert!(ended.written[0].is_some(), "written");
    assert_eq!(ended.written[0], ended.written[2], "in one tick");
}

/// #10418: a check that fails while others of its moment stand is made again without them, with those that were not
/// looked at after it, and nobody is told anything of it.
#[test]
fn i10418_a_check_that_fails_in_the_middle_is_made_again() {
    let table = table_of([1200, 700], 3, (false, true));
    let plans = std::sync::atomic::AtomicUsize::new(0);
    let does = [Does::On, Does::Here, Does::Here];
    let ended = acted_in(&table, &does, |cfg| {
        cfg.test_set_down_planned(move || {
            let n = plans.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            assert!(n != 1, "the second plan fails, as the test asks");
        });
    });
    assert_eq!(ended.answers, vec![Ok(()), Ok(()), Ok(())]);
    let [first, second, third] = [0, 1, 2].map(|k| ended.written[k].expect("written"));
    assert!(first < second, "without it: {:?}", ended.written);
    assert_eq!(second, third, "then both in one tick");
}

/// #10418: two set down in one moment, and where one of them goes something else is put in the tick in which they would be
/// written: nothing of the two is written then, both are looked at again at once, and they are written a tick later,
/// clear of what was put there. Whoever asks, at whatever tick, has both down.
#[test]
fn i10418_where_one_place_is_taken_as_they_are_written_both_are_looked_at_again() {
    let table = table_and([1200, 700], 3, false, |k| k > 0);
    let mut again = 0;
    for tick in 1..=20 {
        let does = [Does::LayAt(2), Does::OnAt(tick), Does::HereAt(tick)];
        let ended = acted_in(&table, &does, |_| {});
        println!("[set down asked at {tick}] {:?}", ended.answers);
        let [put, on, here] = [0, 1, 2].map(|k| &ended.answers[k]);
        assert_eq!((on, here), (&Ok(()), &Ok(())), "asked at {tick}");
        assert_eq!(ended.held[1..], [None, None], "asked at {tick}");
        if put.is_ok() {
            let at = &ended.at;
            assert!(clear(at[0], at[1]), "asked at {tick}, one in the other");
        }
        assert_eq!(ended.written[1], ended.written[2], "asked at {tick}");
        // What is asked in one tick is written in the next.
        let next = Some((tick + 1) * 50_000);
        again += usize::from(ended.written[1] != next);
    }
    assert!((1..5).contains(&again), "the place is taken in {again}");
}
