//! #9282: a hand with a thing in it takes no hold as its body climbs, along a ladder link and up and down a line of holds
//! into a place alike: the record a climb is published with gives the other hand's holds, or the feet's alone. Served, with
//! a Soul's own take, walk, sit and rise; every reading is from the world's log.

use super::*;

/// A standing place 1.55 m up, its stand point 0.7 m out along +z, on three holds: 5 m from the Souls' first spot, clear
/// of every other test's way.
const TOP: i64 = 1_550_000;
const STEPS_HOLDS: [[i64; 3]; 3] = [
    [0, 350_000 - TOP, 290_000],
    [0, 750_000 - TOP, 215_000],
    [0, 1_150_000 - TOP, 145_000],
];

fn steps() -> Id {
    id(9)
}

/// Where the steps stand.
fn stand() -> Vec3 {
    let s = first_spot();
    Vec3::new(s.x - 4_000_000, 0, s.z - 4_000_000)
}

/// [`world`] with the steps standing.
fn world_steps() -> Replica {
    let mut r = world();
    let slot = Value::Array([1, 0, TOP as u64 / 1_000, 0].map(Value::Uint).to_vec());
    let slots = BTreeMap::from([(sim::ground::scene::F_SLOTS, Value::Array(vec![slot]))]);
    let made = create_with(r.version(), steps(), RACK, ground(), stand(), slots);
    let part = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(r.header().hash().to_bytes())),
        (2, Value::Array(vec![made])),
    ])))
    .unwrap();
    r.apply(&Part::read(&part).unwrap())
        .expect("the steps placed");
    r
}

/// Adds the steps' place and its holds to `b`.
pub fn add_steps(b: &mut Bodies, ground: Id) -> Result<(), replica::effects::Refusal> {
    let at = stand();
    b.add_place(PlaceAt {
        thing: steps(),
        place: Place {
            slot: 1,
            height: TOP,
            stand: [0, 700_000],
        },
        point: Vec3::new(at.x, TOP, at.z),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })?;
    let holds = STEPS_HOLDS.map(|[x, y, z]| Vec3::new(x, y, z)).to_vec();
    b.slots.set_holds(steps(), 1, holds);
    Ok(())
}

/// The limbs each record with a line of holds (field 11) gave a hold to, by the move's name, in the log's order.
fn holding(run: &Run, body: Id) -> Vec<(String, BTreeSet<String>)> {
    let word = |v: &Value| match v {
        Value::Text(n) => n.as_str().to_owned(),
        Value::Bytes(b) => String::from_utf8(b.clone()).expect("a word"),
        _ => panic!("a word: {v:?}"),
    };
    let mut out = Vec::new();
    for ev in run
        .log()
        .iter()
        .flat_map(|p| &p.effects)
        .filter(|e| e.envelope.node == body)
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:form-move")
    {
        let Some(Value::Map(r)) = ev.fields.get(&3) else {
            continue;
        };
        let Some(Value::Map(h)) = r.get(&11) else {
            continue;
        };
        let Value::Array(contacts) = &h[&3] else {
            panic!("contacts: {h:?}")
        };
        let took = contacts.iter().filter_map(|c| {
            let Value::Array(c) = c else {
                panic!("a contact: {c:?}")
            };
            c.get(2).map(|_| word(&c[1]))
        });
        out.push((word(&r[&2]), took.collect()));
    }
    out
}

/// Ada, born, with `thing` in her hand by its own take, and the limbs left to climb with.
fn with_in_hand(tag: &str, thing: Id) -> (Run, Client, Id, BTreeSet<String>) {
    let (run, mut a, _b) = serve_built(
        &format!("i9282-{tag}"),
        Mem::with(Vec::new()),
        None,
        world_steps,
        false,
    );
    a.act(JOIN, None, BTreeMap::new()).expect("Ada joins");
    let body = run.body_of(ada()).expect("born");
    a.act("test:take", Some(thing), BTreeMap::new())
        .expect("the take lands");
    let r = run.replay();
    assert_eq!(at(&r, thing).0, Some(body), "{tag}: in her hand");
    let all = sim::slots::hands::hands(&humanoid());
    let free = sim::slots::hands::free_hands(r.tree(), &tree_rules(), body, &all);
    let limbs = ["souls:leg-left", "souls:leg-right"].map(String::from);
    let limbs = limbs
        .into_iter()
        .chain(free.iter().map(|h| h.resource.as_str().to_owned()));
    (run, a, body, limbs.collect())
}

/// Up onto the steps and down again.
fn climbs_the_steps(tag: &str, thing: Id, hands: usize) {
    let (run, mut a, body, limbs) = with_in_hand(tag, thing);
    assert_eq!(limbs.len(), 2 + hands, "{tag}: the hands left free");
    walk_to(&mut a, stand().x, stand().z + 700_000);
    a.act("eden:sit", Some(steps()), BTreeMap::new())
        .expect("up");
    a.act("eden:rise", None, BTreeMap::new()).expect("down");
    let got = holding(&run, body);
    println!("#9282 {tag}: {got:?}");
    assert!(got.len() >= 2, "{tag}: a line up and a line down: {got:?}");
    for (what, took) in &got {
        assert_eq!(took, &limbs, "{tag}: {what}");
    }
    run.stop();
}

#[test]
fn i9282_a_hand_with_a_thing_in_it_holds_no_step_up_into_a_place_or_down() {
    climbs_the_steps("steps", vessel(), 1);
}

#[test]
fn i9282_a_climb_with_a_thing_in_both_hands_is_the_feet_alone() {
    climbs_the_steps("steps-two", crate_(), 0);
}

#[test]
fn i9282_a_hand_with_a_thing_in_it_holds_no_rung_of_a_ladder() {
    let (town, _) = town();
    let ladder = town
        .buildings
        .iter()
        .flat_map(|b| &b.links)
        .find(|l| l.kind == sim::links::Kind::Ladder)
        .expect("the test world's ladder");
    let top = ladder.ends[1].expect("its upper end");
    let (run, mut a, body, limbs) = with_in_hand("ladder", vessel());
    assert_eq!(limbs.len(), 3, "one hand left free");
    let v =
        |n: i64| u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint);
    let to = top.middle();
    let to = Value::Array([to.x, to.y, to.z].map(v).to_vec());
    a.send("eden:walk", Some(top.floor), p(&[(1, to)]));
    // The climb's record, written as she steps on: at most 2,400 looks, 50 ms apart.
    let mut got = Vec::new();
    for _ in 0..2_400 {
        std::thread::sleep(Duration::from_millis(50));
        got = holding(&run, body);
        if !got.is_empty() {
            break;
        }
    }
    println!("#9282 ladder: {got:?}");
    assert_eq!(got.len(), 1, "one climb");
    assert_eq!(got[0], ("souls:climb".to_owned(), limbs));
    run.stop();
}
