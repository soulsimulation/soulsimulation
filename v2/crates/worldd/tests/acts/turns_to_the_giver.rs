//! #11243: whoever is handed something turns to the giver, and the giver to them, as two who begin to talk do. In
//! lockstep: the first walker holds a can and gives it to the second. And #12088: whoever is spoken to by name turns to who
//! speaks, by the same rule.
use super::*;

type Params = BTreeMap<u64, Value>;

fn cup() -> Id {
    id(11_243)
}

/// The test world as built, the two walkers at `at`, as Souls' bodies, and the can in the first one's hand.
fn made(at: [Vec3; 2]) -> Replica {
    let g = ground();
    let all = built().into_iter().map(|(on, c)| match c {
        Change::Create { node, .. } if node == w1() => create(node, BODY, g, at[0]),
        Change::Create { node, .. } if node == w2() => create(node, BODY, g, at[1]),
        c => (on, c),
    });
    let (on, mut can) = create(cup(), CAN, w1(), Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut can {
        pose.frame.slot = Some(1);
        pose.support = Support::Slot;
    }
    world_of(zone_place(), all.chain([(on, can)]).collect())
}

/// `steep`: ten seconds of waiting in the middle of an act, which has neither a hand nor the legs.
const STEEP: &str =
    r#"{ "who": "anyone", "starts": "act", "steps": [{ "step": "wait", "us": 10000000 }] }"#;

/// It, served, its sofa with the form `steep`.
fn holding(at: [Vec3; 2]) -> Run {
    holding_in(at, move || {
        let (town, g) = town();
        bodies_on(town, g, at.map(|p| (g, p)))
    })
}

/// [`holding`] with the bodies `make` makes.
fn holding_in(at: [Vec3; 2], make: impl MakeThem) -> Run {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    for (kind, entry) in &mut all {
        if kind.as_str() == SOFA
            && let Json::Obj(fields) = entry
            && let Some((_, Json::Obj(forms))) = fields.iter_mut().find(|(k, _)| k == "forms")
        {
            forms.push(("steep".into(), parse(STEEP).unwrap()));
        }
    }
    lockstep_kinds(made(at), make, Mem::with(Vec::new()), Json::Obj(all))
}

type Ends = std::sync::mpsc::Receiver<Vec<u8>>;

/// `who` acts `verb` at `target` in tick `tick`: where its answers come.
fn asks(
    run: &Run,
    (who, sequence): (Id, u64),
    (verb, target, params): (&str, Id, Params),
    tick: i64,
) -> Ends {
    let bytes = intent_bytes(who, sequence, verb, Some(target), params);
    let (reply, rx) = std::sync::mpsc::channel();
    let sent = answers::Event::ArrivalAt { tick, bytes, reply };
    run.world.events.send(sent).unwrap();
    rx
}

/// The world runs to tick `tick`.
fn runs(run: &Run, tick: i64) {
    let (done, ran) = std::sync::mpsc::channel();
    let on = answers::Event::RunTo { tick, done };
    run.world.events.send(on).unwrap();
    ran.recv().unwrap();
}

/// The act's one end, when it has ended.
fn end(rx: &Ends) -> Option<Result<Vec<u64>, String>> {
    let mut ends = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
    ends.next().map(|f| answer_in(&f).1)
}

/// The first offers the can to the second in tick `from`, five ticks go by: the offer.
fn offers(run: &Run, from: i64) -> Id {
    offers_as(run, 1, from)
}

/// [`offers`] as the first one's act `sequence`.
fn offers_as(run: &Run, sequence: u64, from: i64) -> Id {
    let give = BTreeMap::from([
        (1, Value::Text(name(&fullname(PAIR)))),
        (2, Value::Text(name("test:first"))),
        (3, Value::Array(vec![w2().to_value()])),
        (4, cup().to_value()),
    ]);
    let offer = ("activity:offer", ground(), give);
    let rx = asks(run, (w1(), sequence), offer, from);
    runs(run, from + 5);
    end(&rx).expect("answered").expect("offered");
    let offers = said(run, replica::activity::OFFER);
    replica::effects::read_id(&offers[0][&1]).unwrap()
}

/// The second says yes to `offer` in tick `from`, and two seconds go by.
fn takes(run: &Run, sequence: u64, offer: Id, from: i64) {
    let yes = ("activity:accept", offer, Params::new());
    let rx = asks(run, (w2(), sequence), yes, from);
    runs(run, from + 40);
    end(&rx).expect("answered").expect("the yes");
}

/// Each body's last pose by the log's rows.
fn poses(run: &Run) -> BTreeMap<Id, Pose> {
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut at = BTreeMap::new();
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                at.insert(body, pose);
            }
        }
    }
    at
}

/// How far one who stands at `from` and faces `q` is turned from `to`, degrees: 0 facing it, 180 with the back to it.
fn off(q: Quat, from: Vec3, to: Vec3) -> f64 {
    let ahead = q.rotate(Vec3::new(1_000_000, 0, 0)).unwrap();
    let way = (to.z - from.z) as f64;
    let way = way.atan2((to.x - from.x) as f64);
    let by = (ahead.z as f64).atan2(ahead.x as f64) - way;
    by.sin().atan2(by.cos()).abs().to_degrees()
}

/// The second stands a metre ahead of the first with its back to them. Once it has said yes it faces them.
#[test]
fn i11243_whoever_is_handed_something_turns_to_the_giver() {
    let from = Vec3::new(-54_000_000, 0, 40_000_000);
    let to = Vec3::new(from.x + 1_000_000, 0, from.z);
    assert!(off(Quat::IDENTITY, to, from) > 179.0, "its back to them");
    let run = holding([from, to]);
    let offer = offers(&run, 5);
    takes(&run, 1, offer, 11);
    let held = parent(&run.replay_on(made([from, to])), cup());
    let now = poses(&run);
    run.stop();
    assert_eq!(held.0, Some(w2()), "it has the can");
    let taker = now.get(&w2()).expect("it turned");
    let by = off(taker.orientation, to, from);
    println!("the taker is turned {by:.1} degrees from the giver");
    assert!(by < 5.0, "it faces the giver: {by:.1} degrees off");
    let giver = now.get(&w1()).map_or(Quat::IDENTITY, |p| p.orientation);
    let by = off(giver, from, to);
    assert!(by < 5.0, "and the giver faces it: {by:.1} degrees off");
}

/// One who sits keeps its seat's facing; the giver, who stood with the back to it, turns.
#[test]
fn i11243_one_who_sits_is_given_it_as_it_sits() {
    let by_sofa = |x, z| Vec3::new(sofa_at().x + x, 0, sofa_at().z + z);
    let at = [by_sofa(400_000, 1_000_000), by_sofa(-500_000, 2_000_000)];
    let run = holding(at);
    let sits = ("test:sit_first", sofa(), Params::new());
    let rx = asks(&run, (w2(), 1), sits, 1);
    runs(&run, 200);
    end(&rx).expect("answered").expect("seated");
    let sat = poses(&run)[&w2()];
    assert_eq!(sat.frame.node, sofa(), "in its seat");
    let offer = offers(&run, 205);
    takes(&run, 2, offer, 211);
    let now = poses(&run);
    run.stop();
    assert_eq!(now[&w2()].orientation, sat.orientation, "as it sat");
    assert_eq!(now[&w2()].frame, sat.frame, "where it sat");
    let seat = by_sofa(-500_000, 100_000);
    let by = off(now[&w1()].orientation, at[0], seat);
    println!("the giver is turned {by:.1} degrees from the one who sits");
    assert!(by < 10.0, "the giver faces the seat: {by:.1} degrees off");
}

/// One who waits in the middle of an act is not turned from its thing: the act has neither hand nor legs of it meanwhile. The
/// giver turns, and the act is done in its time.
#[test]
fn i11243_one_in_the_middle_of_an_act_stays_turned_to_its_thing() {
    let by_sofa = |x, z| Vec3::new(sofa_at().x + x, 0, sofa_at().z + z);
    let at = [by_sofa(0, 2_200_000), by_sofa(0, 1_200_000)];
    let run = holding(at);
    let steep = ("test:steep", sofa(), Params::new());
    let steeps = asks(&run, (w2(), 1), steep, 1);
    runs(&run, 30);
    assert_eq!(end(&steeps), None, "it waits");
    let facing = |run: &Run| (poses(run).get(&w2())).map_or(Quat::IDENTITY, |p| p.orientation);
    let before = facing(&run);
    assert!(off(before, at[1], at[0]) > 45.0, "not to the giver");
    let offer = offers(&run, 31);
    takes(&run, 2, offer, 37);
    let (after, giver) = (facing(&run), poses(&run)[&w1()].orientation);
    assert_eq!(end(&steeps), None, "it still waits");
    runs(&run, 260);
    let done = end(&steeps);
    run.stop();
    assert_eq!(after, before, "as it was turned");
    assert!(off(giver, at[0], at[1]) < 5.0, "the giver turns to it");
    assert!(matches!(done, Some(Ok(_))), "the act is done: {done:?}");
}

/// One who walks off as it says yes walks on, facing its way.
#[test]
fn i11243_one_who_walks_is_not_turned() {
    let from = Vec3::new(-54_000_000, 0, 40_000_000);
    let to = Vec3::new(from.x + 1_000_000, 0, from.z);
    let goal = Vec3::new(to.x + 5_000_000, 0, to.z);
    let run = holding([from, to]);
    let offer = offers(&run, 5);
    let walks = asks(&run, (w2(), 1), ("eden:walk", ground(), point(goal)), 11);
    runs(&run, 13);
    takes(&run, 2, offer, 14);
    let way = poses(&run)[&w2()];
    assert_eq!(end(&walks), None, "it still walks");
    runs(&run, 300);
    let (walked, there) = (end(&walks), poses(&run)[&w2()].position);
    run.stop();
    let by = off(way.orientation, way.position, from);
    assert!(
        by > 150.0,
        "it faces its way: {by:.1} degrees from the giver"
    );
    assert!(matches!(walked, Some(Ok(_))), "it walked: {walked:?}");
    let left = (goal.x - there.x).abs().max((goal.z - there.z).abs());
    assert!(left < 500_000, "it is there: {left} µm off");
}

/// #11914: the second sits in a seat whose standing point is 0.3 m from it, as a drum kit's; the first walks up to them
/// and hands them the can. It stands beside them, at two bodies' room, and the can is theirs, from where the walk
/// ended: a give reaches farther than that. With a wall 0.6 m before the seat it comes round to their side of it: the
/// nearest free ground lay behind the wall.
#[test]
fn i11914_who_walks_up_to_one_who_sits_stands_beside_them_and_hands_it_over() {
    let by_sofa = |x, z| Vec3::new(sofa_at().x + x, 0, sofa_at().z + z);
    // Middle and half sizes, mm, from the sofa.
    const WALL: [i64; 4] = [-500, 700, 2_000, 10];
    for walls in [vec![], vec![WALL]] {
        let walled = !walls.is_empty();
        let at = [by_sofa(-500_000, 2_400_000), by_sofa(-1_200_000, 100_000)];
        let run = holding_in(at, move || {
            let (town, g) = super::blocked_by_whom::town_walled(sofa_at(), &walls);
            let mut b =
                super::blocked_by_whom::standing((town, g), &[(w1(), at[0]), (w2(), at[1])], &[])?;
            let mut seat = sofa_places(g).remove(0);
            seat.place.stand = [0, 300_000];
            b.add_place(seat)?;
            Ok(b)
        });
        let sits = ("test:sit_first", sofa(), Params::new());
        let rx = asks(&run, (w2(), 1), sits, 1);
        runs(&run, 200);
        end(&rx).expect("answered").expect("seated");
        assert_eq!(poses(&run)[&w2()].frame.node, sofa(), "in its seat");
        let walk = ("test:walk", w2(), Params::new());
        let rx = asks(&run, (w1(), 1), walk, 201);
        runs(&run, 700);
        end(&rx).expect("answered").expect("walked up to them");
        let stood = poses(&run)[&w1()].position;
        let seat = by_sofa(-500_000, 100_000);
        let gap = (i128::from(stood.x - seat.x).pow(2) + i128::from(stood.z - seat.z).pow(2))
            .isqrt() as i64;
        println!("walled {walled}: stands at {stood:?}, {gap} µm from the one who sits");
        let offer = offers_as(&run, 2, 705);
        takes(&run, 2, offer, 711);
        let held = parent(&run.replay_on(made(at)), cup());
        run.stop();
        assert!((560_000..=900_000).contains(&gap), "beside them: {gap}");
        if walled {
            assert!(stood.z < by_sofa(0, 700_000).z, "on their side: {stood:?}");
        }
        assert_eq!(held.0, Some(w2()), "they have the can");
    }
}

/// The first says a word in tick `from`, to the second by name when `named`, and five ticks go by.
fn says(run: &Run, sequence: u64, named: bool, from: i64) {
    says_as(run, (w1(), sequence), named, from);
}

/// [`says`] as `who`'s act `sequence`.
fn says_as(run: &Run, (who, sequence): (Id, u64), named: bool, from: i64) {
    let word = Value::Map(BTreeMap::from([(23, Value::Bytes(b"hello".to_vec()))]));
    let mut p = BTreeMap::from([(1, word)]);
    if named {
        p.insert(worldd::words::TO, w2().to_value());
    }
    let (reply, rx) = std::sync::mpsc::channel();
    let bytes = intent_bytes(who, sequence, "test:say", None, p);
    let tick = from;
    let sent = answers::Event::ArrivalAt { tick, bytes, reply };
    run.world.events.send(sent).unwrap();
    runs(run, from + 5);
    end(&rx).expect("answered").expect("said");
}

/// #12088: spoken to by name from behind, one who stands turns to who speaks and stays on its spot. A line to nobody by name
/// turns nobody, nor does one said too far off to be heard.
#[test]
fn i12088_who_is_spoken_to_from_behind_turns_to_who_speaks() {
    let from = Vec3::new(-54_000_000, 0, 40_000_000);
    for (apart, turns) in [(700_000, true), (4_900_000, true), (5_400_000, false)] {
        let to = Vec3::new(from.x + apart, 0, from.z);
        assert!(off(Quat::IDENTITY, to, from) > 179.0, "its back to them");
        let run = holding([from, to]);
        let by = |run: &Run| {
            let p = poses(run).get(&w2()).copied();
            assert!(p.is_none_or(|p| p.position == to), "on its spot");
            off(p.map_or(Quat::IDENTITY, |p| p.orientation), to, from)
        };
        says(&run, 1, false, 5);
        assert!(by(&run) > 179.0, "not said to it");
        says(&run, 2, true, 12);
        let now = by(&run);
        run.stop();
        println!("{apart} µm away: {now:.1} degrees from who speaks");
        assert_eq!(now < 5.0, turns, "{apart} µm away: {now:.1} degrees off");
    }
}

/// #12088: nobody is taken from what they do: one who sits, one in the middle of an act, and one who walks off as the word
/// is said keep their facing, and the act and the walk go on to their end.
#[test]
fn i12088_who_is_at_something_is_not_turned_by_a_word() {
    let by_sofa = |x, z| Vec3::new(sofa_at().x + x, 0, sofa_at().z + z);
    let at = [by_sofa(0, 2_200_000), by_sofa(0, 1_200_000)];
    let facing = |run: &Run| (poses(run).get(&w2())).map_or(Quat::IDENTITY, |p| p.orientation);
    let far = by_sofa(3_000_000, 1_200_000);
    let acts = [
        (("test:sit_first", sofa(), Params::new()), 200),
        (("test:steep", sofa(), Params::new()), 30),
        (("eden:walk", ground(), point(far)), 10),
    ];
    for ((verb, target, params), wait) in acts {
        let run = holding(at);
        let rx = asks(&run, (w2(), 1), (verb, target, params), 1);
        runs(&run, wait);
        let before = facing(&run);
        says(&run, 1, true, wait + 1);
        let after = facing(&run);
        runs(&run, wait + 260);
        let done = end(&rx);
        run.stop();
        assert_eq!(after, before, "{verb}: as it was turned");
        assert!(matches!(done, Some(Ok(_))), "{verb}: done: {done:?}");
    }
}

/// #12088: whom somebody stays turned to is the world's own state: stopped and started again in the middle of it, the world
/// does with the next lines what it does without. It is said on the body with the turn, and only then.
#[test]
fn i12088_a_restart_while_one_stays_turned_changes_nothing() {
    let third = id(30);
    let me = Vec3::new(-54_000_000, 0, 40_000_000);
    let by = |x| Vec3::new(me.x + x, 0, me.z);
    let (left, right) = (by(-1_000_000), by(1_000_000));
    let who = [(w1(), left), (w2(), me), (third, right)];
    let built = || {
        let mut all = vec![create(ground(), OPEN_GROUND, zone_place(), Vec3::ZERO)];
        all.extend(who.map(|(b, at)| create(b, BODY, ground(), at)));
        world_of(zone_place(), all)
    };
    // Where the log last had them, as a served world's stand after a restart.
    let make = |placed: worldd::bodies::Placed| {
        move || {
            let (town, node) = town();
            let frame = Frame { node, slot: None };
            let on = |(b, at)| town.surfaces[&node].place(b, frame, at, Quat::IDENTITY);
            let stand = who.map(on);
            let mut b = Bodies::new(town, 50_000)?;
            for body in stand {
                b.add_body_at(humanoid(), body?, &placed)?;
            }
            Ok(b)
        }
    };
    let runs_so = |restart: bool| {
        let mut run = lockstep_from(built(), make(Default::default()), Mem::with(Vec::new()));
        let looks = |run: &Run| {
            let p = poses(run).get(&w2()).copied();
            off(p.map_or(Quat::IDENTITY, |p| p.orientation), me, left)
        };
        let said = |run: &Run| {
            let now = run.replay_on(built());
            let t = now.tree();
            let n = t.node(t.handle(w2()).expect("a body")).expect("a node");
            n.fields().get(&replica::host::F_TURNED_TO).cloned()
        };
        assert_eq!(said(&run), None, "nobody spoke yet");
        says(&run, 1, true, 5);
        let mut seen = vec![(looks(&run), said(&run))];
        if restart {
            let (store, at) = (run.store.clone(), poses(&run));
            run.stop();
            let placed = at.into_iter().map(|(b, p)| (b, (p, None))).collect();
            run = lockstep_from(built(), make(placed), store);
        }
        for (sequence, tick) in [(1, 20), (2, 80)] {
            says_as(&run, (third, sequence), true, tick);
            seen.push((looks(&run), said(&run)));
        }
        run.stop();
        seen
    };
    let (on, again) = (runs_so(false), runs_so(true));
    assert!(on[0].0 < 5.0 && on[0].1.is_some(), "turned to the first");
    assert_eq!(on[1], on[0], "it stays so for the second's line");
    assert!(on[2].0 > 175.0 && on[2].1 != on[0].1, "then it does not");
    assert_eq!(again, on, "the same with a restart");
}

/// #12088: an order that comes in the very tick of the word is done as if nothing had been said.
#[test]
fn i12088_an_order_in_the_same_moment_wins() {
    let from = Vec3::new(-54_000_000, 0, 40_000_000);
    let to = Vec3::new(from.x + 1_000_000, 0, from.z);
    let goal = Vec3::new(to.x + 3_000_000, 0, to.z);
    let run = holding([from, to]);
    let walks = asks(&run, (w2(), 1), ("eden:walk", ground(), point(goal)), 5);
    says(&run, 1, true, 5);
    runs(&run, 200);
    let (walked, there) = (end(&walks), poses(&run)[&w2()]);
    run.stop();
    assert!(matches!(walked, Some(Ok(_))), "it walked: {walked:?}");
    let left = (goal.x - there.position.x).abs();
    assert!(left < 500_000, "it is there: {left} µm off");
    let by = off(there.orientation, there.position, from);
    assert!(by > 150.0, "facing its way: {by:.1} degrees from the word");
}
