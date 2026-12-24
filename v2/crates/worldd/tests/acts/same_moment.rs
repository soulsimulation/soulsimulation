//! Two Souls who set something on one table in one moment: each is planned on a table without the other's, so the one
//! written second is planned again on the table as it is by then. In lockstep, both asks arriving at tick 1.
use super::*;

/// How wide and deep a mug is, mm.
const MUG: i64 = 90;

fn table() -> Id {
    id(40)
}

fn mugs() -> [Id; 2] {
    [id(41), id(42)]
}

/// The two walkers a metre apart, each with a mug in the hand, at a table 700 mm high whose top is `top` mm.
fn at_a_table([w, d]: [u64; 2]) -> Replica {
    let (g, spot) = (ground(), Vec3::new(-54_000_000, 0, 40_000_000));
    let mut all = built();
    for (who, dx) in [(w1(), -500_000), (w2(), 500_000)] {
        for (_, c) in &mut all {
            if let Change::Create { node, pose, .. } = c
                && *node == who
            {
                pose.position = Vec3::new(spot.x + dx, 0, spot.z + 800_000);
            }
        }
    }
    let mut high = create(table(), RACK, g, spot);
    if let Change::Create { fields, .. } = &mut high.1 {
        let row = [0, 0, w / 2, d / 2, 0, 0, 700].map(Value::Uint).to_vec();
        fields.insert(
            sim::ground::scene::F_SOLIDS,
            Value::Array(vec![Value::Array(row)]),
        );
    }
    all.push(high);
    for (mug, who) in mugs().into_iter().zip([w1(), w2()]) {
        let (on, mut change) = create(mug, VESSEL, who, Vec3::ZERO);
        if let Change::Create { pose, .. } = &mut change {
            pose.frame.slot = Some(1);
            pose.support = Support::Slot;
        }
        all.push((on, change));
    }
    world_of(zone_place(), all)
}

/// Both Souls set their mug on a table of top `top` at tick 1: each one's answer (a refusal's name), and where each mug
/// then is: in whose hand, or how far from the first, mm on the plan.
fn both_at_once(top: [u64; 2]) -> (Vec<Result<(), String>>, Vec<Option<Id>>, [i64; 2]) {
    let mut rules = tree_rules();
    let entry = format!(
        r#"{{ "geometry": {{ "bounds_mm": [{MUG}, 120, {MUG}] }}, "motion": {{ "how": "one_hand" }} }}"#
    );
    let sizes = replica::tree::Sizes::of(&parse(&entry).unwrap());
    rules.sizes.insert(VESSEL.to_owned(), sizes);
    let made = at_a_table(top);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| {
        let (town, g) = town();
        let on = |dx| (g, Vec3::new(-54_000_000 + dx, 0, 40_800_000));
        bodies_on(town, g, [on(-500_000), on(500_000)])
    }));
    cfg.engine = Some((rules, Vec::new()));
    let kinds = Rules {
        kinds: entries().into(),
        moves: Json::Obj(Vec::new()),
    };
    let store = Mem::with(Vec::new());
    let world = answers::start(made.frozen(), kinds, store.clone(), cfg).expect("the world starts");
    let run = Run {
        world,
        store,
        path: std::path::PathBuf::new(),
    };
    let answers: Vec<_> = [w1(), w2()]
        .into_iter()
        .zip(mugs())
        .map(|(soul, mug)| {
            let on = BTreeMap::from([
                (1, Value::Text(name("place:on"))),
                (2, table().to_value()),
            ]);
            let (reply, rx) = std::sync::mpsc::channel();
            let bytes = intent_bytes(soul, 1, "hands:set-down", Some(mug), on);
            let sent = answers::Event::ArrivalAt {
                tick: 1,
                bytes,
                reply,
            };
            run.world.events.send(sent).unwrap();
            rx
        })
        .collect();
    let (done, ran) = std::sync::mpsc::channel();
    let to = answers::Event::RunTo { tick: 100, done };
    run.world.events.send(to).unwrap();
    ran.recv().unwrap();
    let got = answers
        .iter()
        .map(|rx| {
            let mut ends = rx
                .try_iter()
                .filter(|f| answers::progress_of(f).is_none());
            let end = ends.next().expect("an answer");
            assert!(ends.next().is_none(), "one final answer");
            answer_in(&end).1.map(|_| ())
        })
        .collect();
    let now = run.replay_on(made.frozen());
    let place = |mug| {
        let t = now.tree();
        let n = t.node(t.handle(mug).unwrap()).unwrap();
        (n.slot().and(n.parent()), n.place().unwrap().position)
    };
    let [a, b] = mugs().map(place);
    run.world.stop();
    println!("{top:?}: {got:?}, {a:?} {b:?}");
    let apart = [a.1.x - b.1.x, a.1.z - b.1.z].map(|um| um.abs() / 1000);
    (got, vec![a.0, b.0], apart)
}

/// On a table with room both mugs stand, one beside the other. Before, both answers said it was done and the two mugs
/// stood in one spot.
#[test]
fn i10175_two_mugs_set_on_one_table_in_one_moment_stand_beside_each_other() {
    let (got, held, [x, z]) = both_at_once([1200, 700]);
    assert_eq!((got, held), (vec![Ok(()), Ok(())], vec![None, None]));
    assert!(x >= MUG || z >= MUG, "one in the other: {x} mm and {z} mm");
}

/// On a top with room for one alone, the first stands there and the second is refused for want of room, and stays in the
/// hand.
#[test]
fn i10175_where_one_has_room_the_second_of_one_moment_stays_in_the_hand() {
    let (got, held, _) = both_at_once([100, 100]);
    assert_eq!(got, vec![Ok(()), Err("setdown.no-room".to_owned())]);
    assert_eq!(held, vec![None, Some(w2())]);
}
