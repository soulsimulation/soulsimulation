//! #11243: whoever is handed something turns to the giver, and the giver to them, as two who begin to talk do. In
//! lockstep: the first walker holds a can and gives it to the second.
use super::*;

type Params = BTreeMap<u64, Value>;

fn cup() -> Id {
    id(11_243)
}

/// The test world as built, the two walkers at `at` and the can in the first one's hand.
fn made(at: [Vec3; 2]) -> Replica {
    let g = ground();
    let all = built().into_iter().map(|(on, c)| match c {
        Change::Create { node, .. } if node == w1() => create(node, WALKER, g, at[0]),
        Change::Create { node, .. } if node == w2() => create(node, WALKER, g, at[1]),
        c => (on, c),
    });
    let (on, mut can) = create(cup(), CAN, w1(), Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut can {
        pose.frame.slot = Some(1);
        pose.support = Support::Slot;
    }
    world_of(zone_place(), all.chain([(on, can)]).collect())
}

/// It, served.
fn holding(at: [Vec3; 2]) -> Run {
    lockstep_on(made(at), move || {
        let (town, g) = town();
        bodies_on(town, g, at.map(|p| (g, p)))
    })
}

/// `who` acts `verb` at `target` in tick `from`, and the world runs to tick `to`: the act's one end.
fn acts(
    run: &Run,
    (who, sequence): (Id, u64),
    (verb, target, params): (&str, Id, Params),
    (from, to): (i64, i64),
) -> Result<Vec<u64>, String> {
    let bytes = intent_bytes(who, sequence, verb, Some(target), params);
    let (reply, rx) = std::sync::mpsc::channel();
    let tick = from;
    let sent = answers::Event::ArrivalAt { tick, bytes, reply };
    run.world.events.send(sent).unwrap();
    let (done, ran) = std::sync::mpsc::channel();
    let tick = to;
    let on = answers::Event::RunTo { tick, done };
    run.world.events.send(on).unwrap();
    ran.recv().unwrap();
    let mut ends = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
    answer_in(&ends.next().expect("an answer")).1
}

/// The first gives the can to the second from tick `from` on, who says yes; two seconds pass.
fn gives(run: &Run, sequence: u64, from: i64) {
    let give = BTreeMap::from([
        (1, Value::Text(name(&fullname(PAIR)))),
        (2, Value::Text(name("test:first"))),
        (3, Value::Array(vec![w2().to_value()])),
        (4, cup().to_value()),
    ]);
    let asks = ("activity:offer", ground(), give);
    acts(run, (w1(), 1), asks, (from, from + 5)).expect("offered");
    let offers = said(run, replica::activity::OFFER);
    let offer = replica::effects::read_id(&offers[0][&1]).unwrap();
    let yes = ("activity:accept", offer, Params::new());
    acts(run, (w2(), sequence), yes, (from + 6, from + 46)).expect("the yes");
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
    gives(&run, 1, 5);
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
    acts(&run, (w2(), 1), sits, (1, 200)).expect("seated");
    let sat = poses(&run)[&w2()];
    assert_eq!(sat.frame.node, sofa(), "in its seat");
    gives(&run, 2, 205);
    let now = poses(&run);
    run.stop();
    assert_eq!(now[&w2()].orientation, sat.orientation, "as it sat");
    assert_eq!(now[&w2()].frame, sat.frame, "where it sat");
    let seat = by_sofa(-500_000, 100_000);
    let by = off(now[&w1()].orientation, at[0], seat);
    println!("the giver is turned {by:.1} degrees from the one who sits");
    assert!(by < 10.0, "the giver faces the seat: {by:.1} degrees off");
}
