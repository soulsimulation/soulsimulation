//! #8885: on a served world, two Souls carry a tall thing standing, by their own intents through a real gateway.
//! Each holds an end of a level side; the thing keeps its upright, its foot clear of the floor, is walked 8 m and set
//! down standing. A lift under a thing lower than its top as carried, and a way under a beam lower than that, are
//! refused before anybody lifts, with both heights and nothing written. A carrier who leaves, and a restart, each
//! leave it standing where it was.
//!
//! The things are the library's own shapes and grips: each test world's entry takes its bounds and its grip points
//! from the shipped entry (`content/kinds`), so what is lifted here is what a fridge, a wardrobe and a screen state.
//! It stands in the yard at (12, -24) m, its carried side along x.
use super::grips::{crew_at, serve_again};
use super::*;

/// Where the thing stands, µm.
const AT: [i64; 2] = [12_000_000, -24_000_000];

/// The shipped entry of a kind, by its folder and name under `content/kinds`.
fn shipped(path: &str) -> json::Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    json::parse(&std::fs::read_to_string(p.join(path)).unwrap()).unwrap()
}

/// A fixed box in the test world: its middle from [`AT`], its half sides and its heights, mm.
struct Over {
    off: [i64; 2],
    half: [i64; 2],
    heights: [i64; 2],
}

/// The test world with the thing of the shipped entry `path` at [`AT`] and the fixed boxes `over`. The entry is the
/// test world's own copy of a carried kind with the shipped entry's bounds, one walk box of that size, and its grips.
fn tall_thing_world(d: &Path, path: &str, over: &[Over]) -> String {
    let mut facts = json::parse(&world(d)).unwrap();
    let from = shipped(path);
    let bounds = from
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .unwrap();
    let side = |k: usize| match &bounds.arr().unwrap()[k] {
        json::Value::Int(n) => *n,
        _ => panic!("a side"),
    };
    let grips: Vec<(String, json::Value)> = from
        .get("points")
        .and_then(json::Value::obj)
        .unwrap()
        .iter()
        .filter(|(_, p)| p.get("role").and_then(json::Value::str) == Some("grip"))
        .cloned()
        .collect();
    assert!(grips.len() >= 2, "{path}: its grips");
    let mut entry = construction("stair_flight.json");
    let json::Value::Obj(fields) = &mut entry else {
        panic!("entry")
    };
    for (key, value) in fields {
        match key.as_str() {
            "geometry" => {
                *value = json::parse(&format!(
                    r#"{{"bounds_mm":[{},{},{}],"solids_mm":[[0,0,{},{},0,0,{}]]}}"#,
                    side(0),
                    side(1),
                    side(2),
                    side(0) / 2,
                    side(2) / 2,
                    side(1)
                ))
                .unwrap()
            }
            "points" => *value = json::Value::Obj(grips.clone()),
            _ => {}
        }
    }
    std::fs::write(d.join("entries/stair_flight.json"), entry.to_json()).unwrap();
    let json::Value::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"tall-thing@1"));
    let boxes: String = over
        .iter()
        .enumerate()
        .map(|(k, o)| {
            format!(
                r#",{{"id":"over-{k}","def":"testworld-box@1","ref":"testworld-box@1","parent":null,
                "pose":[{},0,{},0],"scale_ppm":1000000,"name":"a fixed box",
                "solids":[[0,0,{},{},0,{},{},5,0]]}}"#,
                AT[0] / 1000 + o.off[0],
                AT[1] / 1000 + o.off[1],
                o.half[0],
                o.half[1],
                o.heights[0],
                o.heights[1]
            )
        })
        .collect();
    let extra = format!(
        r#"{{
        "kinds":[{{"ref":"tall-thing@1","hash":"{hash}","name":"mars:stair_flight","form":"point"}}],
        "things":[{{
            "id":"tall","def":"tall-thing@1","ref":"tall-thing@1","parent":null,
            "pose":[{},0,{},0],"scale_ppm":1000000,"name":"a tall thing"
        }}{boxes}]
    }}"#,
        AT[0] / 1000,
        AT[1] / 1000
    );
    let extra = json::parse(&extra).unwrap();
    for (key, rows) in top {
        if let (json::Value::Arr(a), Some(json::Value::Arr(more))) = (rows, extra.get(key)) {
            a.extend_from_slice(more);
        }
    }
    facts.to_json()
}

impl Soul {
    /// [`Soul::act`], a refusal's reason with its detail (the answer's field 8).
    async fn act_told(
        &mut self,
        verb: &str,
        target: Id,
        parameters: BTreeMap<u64, Value>,
    ) -> Result<(), (String, String)> {
        self.send(verb, target, parameters).await;
        loop {
            let Value::Map(f) = next(&mut self.ws).await else {
                continue;
            };
            let Some(Value::Map(a)) = f.get(&2) else {
                continue;
            };
            if a.get(&2) != Some(&Value::Uint(self.sequence)) {
                continue;
            }
            let text = |k| match a.get(&k) {
                Some(Value::Text(t)) => t.as_str().to_owned(),
                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                _ => String::new(),
            };
            match a.get(&3) {
                Some(Value::Uint(1)) => return Ok(()),
                Some(Value::Uint(2)) => return Err((text(4), text(8))),
                _ => continue,
            }
        }
    }
}

/// A served world with a tall thing, two Souls connected and standing in the yard.
struct Stood {
    dir: PathBuf,
    d: PathBuf,
    served: Served,
    souls: Vec<Soul>,
    bodies: [Id; 2],
    ground: Id,
    thing: Id,
    /// The thing as the world reads the shipped entry.
    load: Load,
    /// Where its front and its back stand to lift it: off its + and its − end.
    places: [Vec3; 2],
}

async fn stood_by(tag: &str, path: &str, over: &[Over]) -> Stood {
    let d = scratch(tag);
    let facts = tall_thing_world(&d, path, over);
    let socket = d.join("s");
    let (dir, ids, served) = seed_and_serve(&d, &facts, (0, -18), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, thing) = (im.nodes["ground"], im.nodes["tall"]);
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &ids).await;
    let mut souls = vec![
        Soul::connect(&url, ids[0], lineage, &tokens[0]).await,
        Soul::connect(&url, ids[1], lineage, &tokens[1]).await,
    ];
    for (i, soul) in souls.iter_mut().enumerate() {
        soul.act(
            "eden:walk",
            ground,
            point(Vec3::new(2 * i as i64 * M, 0, -18 * M)),
        )
        .await
        .unwrap();
    }
    let bodies = [body_of(&dir, ids[0]), body_of(&dir, ids[1])];
    let load = Load::of(&shipped(path)).expect("the shipped entry is a load");
    // Each 50 mm beyond where the load has its end carrier stand, so its body is clear of the thing's own box.
    let [back, front] = load.places();
    let places = [
        Vec3::new(AT[0] + front + 50_000, 0, AT[1]),
        Vec3::new(AT[0] + back - 50_000, 0, AT[1]),
    ];
    Stood {
        dir,
        d,
        served,
        souls,
        bodies,
        ground,
        thing,
        load,
        places,
    }
}

/// Every sample of the carry's node the world wrote, in order.
fn node_poses(dir: &Path, carry: Id) -> Vec<Pose> {
    effects(dir)
        .into_iter()
        .filter_map(|e| match e.body {
            Body::Changes(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .filter_map(|row| match row.change {
            Change::Motion(motion) if motion.node == carry => Some(motion.pose),
            _ => None,
        })
        .collect()
}

/// Waits until the world says the carry's lift is over.
async fn lift_over(dir: &Path, carry: Id) {
    let end = Instant::now() + Duration::from_secs(30);
    while !effects(dir)
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .any(|ev| {
            ev.name.as_str() == "souls:carry-track"
                && ev.fields.get(&1) == Some(&carry.to_value())
                && matches!(ev.fields.get(&3), Some(Value::Text(t)) if t.as_str() == "souls:lifted")
        })
    {
        assert!(Instant::now() < end, "the lift never ended");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The thing's own pose on the ground with its carry's node at `node`, the thing in its slot at `rider`. Its origin
/// is the middle of its foot.
fn thing_at(node: Pose, rider: Pose) -> (Vec3, replica::pose::Quat) {
    let at = node
        .position
        .plus(node.orientation.rotate(rider.position).unwrap())
        .unwrap();
    (at, node.orientation.then(rider.orientation).unwrap())
}

/// Whether `q` is a turn about the vertical and nothing else: the thing's upright is kept exactly.
fn upright(q: replica::pose::Quat) -> bool {
    let up = q.rotate(Vec3::new(0, 1_000_000, 0)).unwrap();
    up.x.abs() <= 2 && up.z.abs() <= 2 && up.y > 0
}

/// The crew made and the thing lifted with no destination; the carry, and the thing's place in its slot.
async fn lifted_standing(y: &mut Stood) -> (Id, Pose) {
    let carry = crew_at(
        &mut y.souls,
        &y.dir,
        y.ground,
        &y.bodies,
        &[0, 1],
        &y.places,
    )
    .await;
    still(&y.dir, &y.bodies).await;
    let got = y.souls[0]
        .act_told(
            "carry:lift",
            carry,
            BTreeMap::from([(1, y.thing.to_value())]),
        )
        .await;
    got.expect("two Souls lift it standing");
    lift_over(&y.dir, carry).await;
    let moves = moves_of(&y.dir, y.thing);
    let [rider] = moves.as_slice() else {
        panic!("one change of hands: {moves:?}")
    };
    assert_eq!(rider.frame.node, carry, "into the crew's slot");
    (carry, *rider)
}

/// Two Souls lift a fridge (1.685 m high, 0.67 m along its carried side) and a screen (2.288 m high, over the 2.1 m
/// a load's top otherwise keeps under), walk each 8 m and set it down. Every sample of the carry has the thing
/// upright, turned about the vertical only; held, its foot is off the floor by what its grips at hand height give
/// (150 mm) or by the least a load keeps (50 mm, never under the floor); set down, it stands on the ground about 8 m
/// from where it stood. On main the fridge and the screen are no loads, and this entry's grips, at one height on a
/// thing taller than wide, do not read as a load's.
#[tokio::test(flavor = "multi_thread")]
async fn standing_two_souls_lift_a_tall_thing_carry_it_8_m_and_set_it_down_upright() {
    for (tag, path, foot, top) in [
        ("st-fridge", "kitchen/fridge.json", 150_000, 1_835_000),
        ("st-screen", "signage/screen.json", 50_000, 2_338_000),
    ] {
        let mut y = stood_by(tag, path, &[]).await;
        assert_eq!(
            y.load.as_held().unwrap().1,
            [foot, top],
            "{path}: as carried"
        );
        let (carry, rider) = lifted_standing(&mut y).await;
        let rise = node_poses(&y.dir, carry);
        let (first, last) = (*rise.first().unwrap(), *rise.last().unwrap());
        let (m0, _) = thing_at(first, rider);
        let (m1, _) = thing_at(last, rider);
        println!(
            "{path}: {} samples of the lift, its foot from {} to {} mm above the ground",
            rise.len(),
            m0.y / 1000,
            m1.y / 1000
        );
        assert!(m0.y.abs() <= 2, "the lift starts where it stood: {m0:?}");
        assert!(
            (m1.y - foot).abs() <= 2_000,
            "held, its foot is {foot} µm off the floor: {}",
            m1.y
        );
        // The front walks 8 m the way it leads; the crew goes with it.
        let to = Vec3::new(y.places[0].x + 8 * M, 0, y.places[0].z);
        let walked = y.souls[0].act_told("eden:walk", y.ground, point(to)).await;
        println!(
            "{path}: the walk answered {walked:?}; broke off {:?}",
            broke(&y.dir)
        );
        walked.expect("the front walks it 8 m");
        still(&y.dir, &y.bodies).await;
        let all = node_poses(&y.dir, carry);
        assert!(all.len() > rise.len(), "it was walked");
        for (k, p) in all.iter().enumerate() {
            let (at, q) = thing_at(*p, rider);
            assert!(
                upright(q),
                "{path}: sample {k} is a turn about the vertical only: {q:?}"
            );
            assert!(at.y >= -2, "{path}: sample {k}, its foot under the floor");
            if k >= rise.len() {
                assert!(
                    (at.y - foot).abs() <= 2_000,
                    "{path}: walked with its foot {foot} µm up: sample {k} at {}",
                    at.y
                );
            }
        }
        y.souls[1]
            .act("carry:set-down", carry, BTreeMap::new())
            .await
            .expect("set down");
        for s in y.souls.iter_mut() {
            s.act("activity:leave", carry, BTreeMap::new())
                .await
                .expect("a leave is always accepted");
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(broke(&y.dir), Vec::<String>::new(), "never broken off");
        let moves = moves_of(&y.dir, y.thing);
        let [_, down] = moves.as_slice() else {
            panic!("lifted once and set down once: {moves:?}")
        };
        println!(
            "{path}: set down at {:?} turned {:?}",
            down.position, down.orientation
        );
        assert_eq!(down.frame.node, y.ground, "at rest on the ground");
        assert_eq!(down.position.y, 0, "on the ground, not in it or over it");
        assert!(
            upright(down.orientation),
            "standing: {:?}",
            down.orientation
        );
        assert!(
            (down.position.x - AT[0] - 8 * M).abs() < M && (down.position.z - AT[1]).abs() < M,
            "about 8 m from where it stood, the way its front led: {:?}",
            down.position
        );
        drop(y.served);
    }
}

/// A shelf over the fridge, lower than its top as carried (1.835 m): the lift is refused before the fridge changes
/// hands, with both heights, and nothing is written. One above its top as carried does not stop it. On main, by
/// reading, no check before a lift by the ends reads what is over the load.
#[tokio::test(flavor = "multi_thread")]
async fn standing_a_lift_under_a_box_lower_than_the_carried_top_is_refused_with_nothing_written() {
    for (heights, stops) in [([1750, 1800], true), ([1900, 2000], false)] {
        let shelf = Over {
            off: [0, 0],
            half: [100, 100],
            heights,
        };
        let mut y = stood_by(
            &format!("st-over-{}", heights[0]),
            "kitchen/fridge.json",
            &[shelf],
        )
        .await;
        if !stops {
            lifted_standing(&mut y).await;
            drop(y.served);
            continue;
        }
        let carry = crew_at(
            &mut y.souls,
            &y.dir,
            y.ground,
            &y.bodies,
            &[0, 1],
            &y.places,
        )
        .await;
        still(&y.dir, &y.bodies).await;
        let (name, why) = y.souls[0]
            .act_told(
                "carry:lift",
                carry,
                BTreeMap::from([(1, y.thing.to_value())]),
            )
            .await
            .expect_err("a shelf in the heights it rises through");
        println!("a lift under a shelf: {name}: {why}");
        assert_eq!(name, "carry-load-blocked");
        assert!(
            why.contains("lifted, it reaches from 150 to 1835 mm above the floor")
                && why.contains("is from 1750 to 1800 mm above the floor"),
            "both heights: {why}"
        );
        assert!(
            moves_of(&y.dir, y.thing).is_empty(),
            "nothing changed hands"
        );
        assert!(node_poses(&y.dir, carry).is_empty(), "nothing moved");
        drop(y.served);
    }
}

/// A screen, 2.338 m to its top as carried, with a way named under a beam 2.1 m up that crosses it 6 m ahead: the
/// lift is refused before anybody lifts, the words hold both heights, nothing is written. With no way named it is
/// lifted there, under the open sky. On main the straight way was read at a walking body's heights only, to 1.8 m.
#[tokio::test(flavor = "multi_thread")]
async fn standing_a_way_under_a_beam_lower_than_the_load_is_refused_before_the_lift() {
    let beam = Over {
        off: [6_000, 0],
        half: [100, 8_000],
        heights: [2100, 2300],
    };
    let mut y = stood_by("st-beam", "signage/screen.json", &[beam]).await;
    let carry = crew_at(
        &mut y.souls,
        &y.dir,
        y.ground,
        &y.bodies,
        &[0, 1],
        &y.places,
    )
    .await;
    still(&y.dir, &y.bodies).await;
    let lift = BTreeMap::from([(1, y.thing.to_value())]);
    let mut to = lift.clone();
    to.insert(
        2,
        Value::Array(vec![int(AT[0] + 11 * M), int(0), int(AT[1])]),
    );
    let (name, why) = y.souls[0]
        .act_told("carry:lift", carry, to)
        .await
        .expect_err("a way under a beam lower than its top");
    println!("a way under a beam: {name}: {why}");
    // No way within the search's room, or none found in its budget: either is a refusal before the lift.
    assert!(
        name == "carry-load-blocked" || name == "carry-unproven",
        "{name}"
    );
    assert!(
        why.contains("from 50 to 2338 mm above the floor")
            && why.contains("from 2100 to 2300 mm above the floor"),
        "both heights: {why}"
    );
    assert!(
        moves_of(&y.dir, y.thing).is_empty(),
        "nothing changed hands"
    );
    assert!(node_poses(&y.dir, carry).is_empty(), "nothing moved");
    let got = y.souls[0].act_told("carry:lift", carry, lift).await;
    got.expect("with no way named, it is lifted where it stands");
    drop(y.served);
}

/// A wardrobe (1.975 m high) held by two: the back leaves mid-walk, and the wardrobe is set down standing where it
/// was, on the ground. Then, in a second world, a restart mid-carry: the world sets it down standing where its node
/// was, at its own turn.
#[tokio::test(flavor = "multi_thread")]
async fn standing_a_carrier_who_leaves_and_a_restart_each_leave_it_standing_where_it_was() {
    for restart in [false, true] {
        let tag = if restart { "st-re" } else { "st-leave" };
        let mut y = stood_by(tag, "storage/wardrobe.json", &[]).await;
        let (carry, rider) = lifted_standing(&mut y).await;
        let east = Vec3::new(y.places[0].x + 8 * M, 0, y.places[0].z);
        y.souls[0].send("eden:walk", y.ground, point(east)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        // Where its node is when the world stops or the back lets go.
        let mut node = None;
        let served = if restart {
            drop(y.served);
            node = node_poses(&y.dir, carry).last().copied();
            let served = serve_again(&y.dir, &y.d.join("s2"));
            served.line("listening ", 180);
            served
        } else {
            y.souls[1]
                .act("activity:leave", carry, BTreeMap::new())
                .await
                .expect("a leave is always accepted");
            y.served
        };
        let end = Instant::now() + Duration::from_secs(60);
        let down = loop {
            if let [_, down] = moves_of(&y.dir, y.thing).as_slice() {
                break *down;
            }
            assert!(Instant::now() < end, "never set down");
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        let node = node.unwrap_or_else(|| *node_poses(&y.dir, carry).last().unwrap());
        let (held, turned) = thing_at(node, rider);
        println!(
            "{tag}: held at {held:?} turned {turned:?}; set down at {:?} turned {:?}; {:?}",
            down.position,
            down.orientation,
            broke(&y.dir)
        );
        assert_eq!(down.frame.node, y.ground);
        assert_eq!(down.position.y, 0, "at rest on the ground");
        assert!(
            upright(down.orientation),
            "standing: {:?}",
            down.orientation
        );
        assert!(
            down.position.x > AT[0] + 300_000,
            "it had been walked: {:?}",
            down.position
        );
        if restart {
            assert_eq!(
                broke(&y.dir).last().map(String::as_str),
                Some("souls:world-restarted")
            );
            assert!(
                (down.position.x - held.x).abs() <= 2_000
                    && (down.position.z - held.z).abs() <= 2_000,
                "straight down from where its node was: {:?} from {held:?}",
                down.position
            );
            let d = |a: replica::pose::Quat| a.rotate(Vec3::new(1_000_000, 0, 0)).unwrap();
            let (a, b) = (d(down.orientation), d(turned));
            assert!(
                (a.x - b.x).abs() <= 2_000 && (a.z - b.z).abs() <= 2_000,
                "at its own turn: {:?}, held {turned:?}",
                down.orientation
            );
        }
        drop(served);
    }
}

/// A doorway in a wall on open ground 5 m ahead: an opening 1.2 m wide under a lintel from 1.9 m up. A fridge, 0.693 m
/// across and 1.835 m to its top as carried, is lifted with its way named through it, walked through and set down
/// beyond it, never broken off. A wardrobe, 2.037 m to its top as carried, with the same way named, is refused before
/// anybody lifts, with both heights, and nothing is written. On main neither is a load.
#[tokio::test(flavor = "multi_thread")]
async fn standing_through_a_doorway_that_takes_it_and_refused_at_one_that_does_not() {
    // The wall runs 9 m either side of the opening, so no way round it is within the search's room.
    let doorway = || {
        [
            Over {
                off: [5_000, -4_800],
                half: [100, 4_200],
                heights: [0, 2100],
            },
            Over {
                off: [5_000, 4_800],
                half: [100, 4_200],
                heights: [0, 2100],
            },
            Over {
                off: [5_000, 0],
                half: [100, 600],
                heights: [1900, 2100],
            },
        ]
    };
    // The fridge goes through.
    let mut y = stood_by("st-door", "kitchen/fridge.json", &doorway()).await;
    let carry = crew_at(
        &mut y.souls,
        &y.dir,
        y.ground,
        &y.bodies,
        &[0, 1],
        &y.places,
    )
    .await;
    still(&y.dir, &y.bodies).await;
    let beyond = Vec3::new(y.places[0].x + 8 * M, 0, y.places[0].z);
    let named = |thing: Id| {
        BTreeMap::from([
            (1, thing.to_value()),
            (2, Value::Array(vec![int(beyond.x), int(0), int(beyond.z)])),
        ])
    };
    let got = y.souls[0]
        .act_told("carry:lift", carry, named(y.thing))
        .await;
    got.expect("its way through the doorway is clear, foot to top");
    lift_over(&y.dir, carry).await;
    let walked = y.souls[0]
        .act_told("eden:walk", y.ground, point(beyond))
        .await;
    println!(
        "through the doorway: the walk answered {walked:?}; broke off {:?}",
        broke(&y.dir)
    );
    walked.expect("the front walks it through");
    still(&y.dir, &y.bodies).await;
    y.souls[1]
        .act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("set down");
    for s in y.souls.iter_mut() {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("a leave is always accepted");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(broke(&y.dir), Vec::<String>::new(), "never broken off");
    let moves = moves_of(&y.dir, y.thing);
    let [_, down] = moves.as_slice() else {
        panic!("lifted once and set down once: {moves:?}")
    };
    println!("through the doorway: set down at {:?}", down.position);
    assert_eq!(down.frame.node, y.ground);
    assert_eq!(down.position.y, 0);
    assert!(
        upright(down.orientation),
        "standing: {:?}",
        down.orientation
    );
    assert!(
        down.position.x > AT[0] + 6 * M,
        "beyond the doorway, 5 m from where it stood: {:?}",
        down.position
    );
    drop(y.served);

    // The wardrobe does not.
    let mut y = stood_by("st-door-no", "storage/wardrobe.json", &doorway()).await;
    let carry = crew_at(
        &mut y.souls,
        &y.dir,
        y.ground,
        &y.bodies,
        &[0, 1],
        &y.places,
    )
    .await;
    still(&y.dir, &y.bodies).await;
    let (name, why) = y.souls[0]
        .act_told("carry:lift", carry, named(y.thing))
        .await
        .expect_err("a lintel lower than its top as carried");
    println!("a doorway too low: {name}: {why}");
    assert!(
        name == "carry-load-blocked" || name == "carry-unproven",
        "{name}"
    );
    assert!(
        why.contains("from 62 to 2037 mm above the floor")
            && why.contains("from 1900 to 2100 mm above the floor"),
        "both heights: {why}"
    );
    assert!(
        moves_of(&y.dir, y.thing).is_empty(),
        "nothing changed hands"
    );
    assert!(node_poses(&y.dir, carry).is_empty(), "nothing moved");
    drop(y.served);
}

/// Whether any of a body standing at `feet` (a cylinder `radius` round and `height` high, less 5 mm all round) is
/// inside the thing's own box, its origin at `at` turned `q`.
fn in_body(load: &Load, (at, q): (Vec3, replica::pose::Quat), feet: Vec3, size: [i64; 2]) -> bool {
    let axes = [(1, 0, 0), (0, 1, 0), (0, 0, 1)]
        .map(|(x, y, z)| q.rotate(Vec3::new(x * M, y * M, z * M)).unwrap())
        .map(|v| [v.x, v.y, v.z].map(|v| v as f64 / M as f64));
    let mid = at.plus(q.rotate(load.middle).unwrap()).unwrap();
    let half = [load.half.x, load.half.y, load.half.z];
    let [radius, height] = size.map(|v| (v - 5_000) as f64);
    (0..=40).any(|h| {
        (0..32).any(|a| {
            [0.0, 0.5, 1.0].iter().any(|r| {
                let turn = f64::from(a) * std::f64::consts::TAU / 32.0;
                let d = [
                    (feet.x - mid.x) as f64 + r * radius * turn.cos(),
                    (feet.y - mid.y) as f64 + 5_000.0 + (height - 5_000.0) * f64::from(h) / 40.0,
                    (feet.z - mid.z) as f64 + r * radius * turn.sin(),
                ];
                (0..3).all(|k| {
                    let along: f64 = (0..3).map(|i| d[i] * axes[k][i]).sum();
                    along.abs() < half[k] as f64
                })
            })
        })
    })
}

/// #8486: a standing frame turns flat as it rises, along the line between its two carriers. Carriers who stand where
/// it comes down are refused before it moves, with where to stand; from there it is lifted, and no sample of the lift
/// has it in either body. Each standing load the library offers, along x and along z, its front on either side.
#[tokio::test(flavor = "multi_thread")]
async fn standing_i8486_a_frame_that_turns_flat_goes_through_neither_of_its_carriers() {
    for (tag, path, way) in [
        ("st-frame-x", "construction/rack_upright.json", [1, 0]),
        ("st-frame-z", "construction/rack_upright.json", [0, -1]),
        (
            "st-frame-12",
            "construction/rack_upright_12ft.json",
            [-1, 0],
        ),
        ("st-frame-6m", "construction/rack_upright_6m.json", [0, 1]),
        ("st-bent-x", "carpentry/timber_bent.json", [-1, 0]),
        ("st-bent-z", "carpentry/timber_bent.json", [0, 1]),
    ] {
        let mut y = stood_by(tag, path, &[]).await;
        // 100 mm beyond where its ends come down: within reach of its grips, and 180 mm in the way.
        let near = y.load.half_length + 100_000;
        let at = |s: i64| Vec3::new(AT[0] + s * way[0] * near, 0, AT[1] + s * way[1] * near);
        let carry = crew_at(
            &mut y.souls,
            &y.dir,
            y.ground,
            &y.bodies,
            &[0, 1],
            &[at(1), at(-1)],
        )
        .await;
        still(&y.dir, &y.bodies).await;
        let thing = BTreeMap::from([(1, y.thing.to_value())]);
        let (name, why) = y.souls[0]
            .act_told("carry:lift", carry, thing.clone())
            .await
            .expect_err("it would come down on its carriers");
        println!("{tag}: {name}: {why}");
        assert_eq!(name, "part.through-holder");
        assert!(
            moves_of(&y.dir, y.thing).is_empty(),
            "nothing changed hands"
        );
        assert!(node_poses(&y.dir, carry).is_empty(), "nothing moved");

        // Where the words say: its back, then its front.
        let said: Vec<i64> = why
            .split(['=', ' '])
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w[0] == "x" || w[0] == "z")
            .map(|w| w[1].parse::<i64>().unwrap() * 1000)
            .collect();
        let [bx, bz, fx, fz] = said[..] else {
            panic!("two places: {why}")
        };
        let places = [Vec3::new(fx, 0, fz), Vec3::new(bx, 0, bz)];
        for (soul, p) in y.souls.iter_mut().zip(places) {
            soul.act("eden:walk", y.ground, point(p)).await.unwrap();
        }
        together(&y.dir, &y.bodies, &places, 60).await;
        still(&y.dir, &y.bodies).await;
        let lifted = y.souls[0].act_told("carry:lift", carry, thing).await;
        lifted.expect("lifted from where the words said");
        lift_over(&y.dir, carry).await;
        let moves = moves_of(&y.dir, y.thing);
        let [rider] = moves.as_slice() else {
            panic!("one change of hands: {moves:?}")
        };
        let rise = node_poses(&y.dir, carry);
        assert!(rise.len() > 5, "{tag}: {} samples", rise.len());
        for (k, p) in rise.iter().enumerate() {
            for (who, feet) in ["front", "back"].iter().zip(places) {
                assert!(
                    !in_body(&y.load, thing_at(*p, *rider), feet, [280_000, 1_750_000]),
                    "{tag}: sample {k} is in its {who}'s body: {p:?}"
                );
            }
        }
        // The measure does find it where the first crew stood.
        let last = thing_at(*rise.last().unwrap(), *rider);
        assert!(in_body(&y.load, last, at(1), [280_000, 1_750_000]), "{tag}");
        drop(y.served);
    }
}
