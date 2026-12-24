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
fn at_a_table([w, d]: [u64; 2], souls: usize) -> Replica {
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
    let mut high = create(table(), RACK, g, spot());
    if let Change::Create { fields, .. } = &mut high.1 {
        let rows = |row: &[u64]| {
            let row = row.iter().map(|v| Value::Uint(*v)).collect();
            Value::Array(vec![Value::Array(row)])
        };
        let solids = rows(&[0, 0, w / 2, d / 2, 0, 0, 700]);
        fields.insert(sim::ground::scene::F_SOLIDS, solids);
        fields.insert(sim::ground::scene::F_SLOTS, rows(&[1, 0, 700, 0]));
    }
    all.push(high);
    for (mug, who) in mugs().into_iter().zip(walkers()).take(souls) {
        let (on, mut change) = create(mug, VESSEL, who, Vec3::ZERO);
        if let Change::Create { pose, .. } = &mut change {
            pose.frame.slot = Some(1);
            pose.support = Support::Slot;
        }
        all.push((on, change));
    }
    world_of(zone_place(), all)
}

/// The test world's entries, a vessel's stating how large it is, and a table's with a place in the middle of its top and
/// a form that puts what the actor holds there.
fn with_mugs() -> Json {
    let mug = format!(
        r#"{{ "format": "souls-entry/1", "kind": "{VESSEL}", "owner": "thing",
      "points": {{ "grip": {{ "role": "grip", "at_mm": [0, 100, 0] }} }},
      "geometry": {{ "bounds_mm": [{MUG}, 120, {MUG}] }}, "motion": {{ "how": "one_hand" }}, "forms": {{}} }}"#
    );
    let high = format!(
        r#"{{ "format": "souls-entry/1", "kind": "{RACK}", "owner": "thing",
      "slots": {{ "top": {{ "admits": "thing", "at_mm": [0, 700, 0] }} }},
      "forms": {{ "lay": {{ "who": "anyone", "starts": "act",
        "takes": {{ "item": {{ "type": "thing", "select": {{ "of": "things", "in": "held", "anchor": "me",
          "order": "nearest", "rank": 1 }} }} }},
        "needs": [{{ "need": "held_by_actor", "thing": {{ "arg": "item" }} }}], "steps": [],
        "effects": [{{ "change": "reparent", "what": {{ "arg": "item" }}, "into": "top", "event": "laid" }}] }} }} }}"#
    );
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    all.retain(|(kind, _)| kind != VESSEL && kind != RACK);
    all.push((VESSEL.into(), parse(&mug).unwrap()));
    all.push((RACK.into(), parse(&high).unwrap()));
    Json::Obj(all)
}

/// What a Soul does with its mug, and at which tick.
#[derive(Clone, Copy)]
enum Does {
    /// Sets it down on the table.
    On(i64),
    /// Sets it down where the Soul stands.
    Here(i64),
    /// Puts it into the place in the middle of the table's top.
    Lay(i64),
}

/// How the acts ended.
struct Ended {
    /// Each one's answer, or its refusal's name.
    answers: Vec<Result<(), String>>,
    /// Whose hand each mug is in, if any.
    held: Vec<Option<Id>>,
    /// Where each mug is in the root's frame, mm.
    at: Vec<Vec3>,
}

impl Ended {
    /// Whether mugs `a` and `b` stand clear of each other on the plan.
    fn clear(&self, a: usize, b: usize) -> bool {
        let (a, b) = (self.at[a], self.at[b]);
        (a.x - b.x).abs() >= MUG || (a.z - b.z).abs() >= MUG
    }
}

/// Each Soul does as `does` says at a table of top `top`, in a world set up by `with`.
fn acted(top: [u64; 2], does: &[Does], with: impl FnOnce(&mut Config)) -> Ended {
    let souls = does.len();
    let made = at_a_table(top, souls);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, g) = town();
        let frame = Frame { node: g, slot: None };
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
            let (tick, verb, on, args) = match *does {
                Does::On(tick) => {
                    let on = BTreeMap::from([word("place:on"), (2, table().to_value())]);
                    (tick, "hands:set-down", mug, on)
                }
                Does::Here(tick) => {
                    let here = BTreeMap::from([word("place:here")]);
                    (tick, "hands:set-down", mug, here)
                }
                Does::Lay(tick) => (tick, "test:lay", table(), BTreeMap::new()),
            };
            let (reply, rx) = std::sync::mpsc::channel();
            let bytes = intent_bytes(soul, 1, verb, Some(on), args);
            let sent = answers::Event::ArrivalAt { tick, bytes, reply };
            run.world.events.send(sent).unwrap();
            rx
        })
        .collect();
    let (done, ran) = std::sync::mpsc::channel();
    let to = answers::Event::RunTo { tick: 100, done };
    run.world.events.send(to).unwrap();
    ran.recv().unwrap();
    let got: Vec<_> = answers
        .iter()
        .map(|rx| {
            let mut ends = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
            let end = ends.next().expect("an answer");
            assert!(ends.next().is_none(), "one final answer");
            let got = answer_in(&end).1.map(|_| ());
            if got.is_err() {
                println!("[words] {}", super::place_on_another::detail_in(&end));
            }
            got
        })
        .collect();
    let now = run.replay_on(made.frozen());
    let t = now.tree();
    let (held, at) = mugs()[..souls]
        .iter()
        .map(|mug| {
            let x = sim::ground::scene::xform_to(t, t.handle(*mug).unwrap(), t.root());
            let p = x.map(|x| x.pos).unwrap_or(Vec3::ZERO);
            let holder = parent(&now, *mug).0.filter(|p| walkers().contains(p));
            (holder, Vec3::new(p.x / 1000, p.y / 1000, p.z / 1000))
        })
        .unzip();
    run.world.stop();
    println!("[ended] {top:?}: {got:?}, {held:?}, {at:?}");
    Ended {
        answers: got,
        held,
        at,
    }
}

/// On a table with room both mugs stand, one beside the other. Before, both answers said it was done and the two mugs
/// stood in one spot.
#[test]
fn i10296_two_mugs_set_on_one_table_in_one_moment_stand_beside_each_other() {
    let ended = acted([1200, 700], &[Does::On(1); 2], |_| {});
    assert_eq!(ended.answers, vec![Ok(()), Ok(())]);
    assert_eq!(ended.held, vec![None, None]);
    assert!(ended.clear(0, 1), "one in the other: {:?}", ended.at);
}

/// On a top with room for one alone, the first stands there and the second is refused for want of room, and stays in the
/// hand.
#[test]
fn i10296_where_one_has_room_the_second_of_one_moment_stays_in_the_hand() {
    let ended = acted([100, 100], &[Does::On(1); 2], |_| {});
    let no_room = Err("setdown.no-room".to_owned());
    assert_eq!(ended.answers, vec![Ok(()), no_room]);
    assert_eq!(ended.held, vec![None, Some(w2())]);
}

/// Of three at one spot, each planned again once at most, the third is told to ask again and keeps its mug. Before, it
/// was written where it had been planned last, into the second.
#[test]
fn i10296_past_the_last_plan_a_mug_stays_in_the_hand_and_is_never_put_into_another() {
    let ended = acted([1200, 700], &[Does::On(1); 3], |cfg| {
        cfg.test_set_down_again(1);
    });
    let again = Err("edit.stale".to_owned());
    assert_eq!(ended.answers, vec![Ok(()), Ok(()), again]);
    assert_eq!(ended.held, vec![None, None, Some(walkers()[2])]);
    assert!(ended.clear(0, 1), "one in the other: {:?}", ended.at);
}

/// With room and plans enough all three stand, each clear of the others.
#[test]
fn i10296_three_mugs_of_one_moment_stand_clear_of_each_other() {
    let ended = acted([1200, 700], &[Does::On(1); 3], |_| {});
    assert_eq!(ended.answers, vec![Ok(()), Ok(()), Ok(())]);
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        assert!(ended.clear(a, b), "{a} in {b}: {:?}", ended.at);
    }
}

/// A mug put into the place in the middle of the top counts as one set down there does, in the same tick and after.
#[test]
fn i10296_a_mug_set_down_goes_beside_one_put_into_a_place_of_the_top_in_one_moment() {
    for at in [1, 2] {
        let ended = acted([1200, 700], &[Does::Lay(1), Does::On(at)], |_| {});
        assert_eq!(ended.answers, vec![Ok(()), Ok(())], "at {at}");
        assert_eq!(ended.held, vec![None, None], "at {at}");
        assert!(ended.clear(0, 1), "one in the other: {:?}", ended.at);
    }
}

/// Two mugs set down a metre apart in one moment are both written as planned: here nothing may be planned again.
#[test]
fn i10296_mugs_that_do_not_meet_are_not_planned_again() {
    let ended = acted([1200, 700], &[Does::Here(1); 2], |cfg| {
        cfg.test_set_down_again(0);
    });
    assert_eq!(ended.answers, vec![Ok(()), Ok(())]);
    assert!(ended.clear(0, 1), "one in the other: {:?}", ended.at);
}

/// A plan that fails is answered by name, its mug still in the hand, and the next one is planned as ever.
#[test]
fn i10296_a_failed_plan_is_answered_and_the_next_goes_on() {
    let failed = std::sync::atomic::AtomicBool::new(false);
    let ended = acted([1200, 700], &[Does::On(1); 2], |cfg| {
        cfg.test_set_down_planned(move || {
            let first = !failed.swap(true, std::sync::atomic::Ordering::Relaxed);
            assert!(!first, "the first plan fails, as the test asks");
        });
    });
    assert_eq!(ended.answers, vec![Err("edit.failed".to_owned()), Ok(())]);
    assert_eq!(ended.held, vec![Some(w1()), None]);
}
