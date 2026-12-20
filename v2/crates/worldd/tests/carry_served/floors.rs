//! #8784: two Souls carry a load together on a building's floor, on a served world by their own intents through a real
//! gateway. A crew's node lives on the open ground and never changes parent; its carriers' floor is the frame it works
//! in. N2's test world: a rack beam on the hall's floor (a ground storey), one upstairs in the building (turned 33
//! degrees, its first floor 3 m up), and one on the open ground in front of the hall's front door.
//!
//! - Offered at the hall's floor, the crew is made on the open ground (main: `child-not-admitted`).
//! - Lifted by carriers who stand on that floor, the beam is carried and set down there (main: `frame-mismatch`).
//! - Walked from the open ground toward the hall's floor, the crew is held at the doorway and told so, nothing set down
//!   (main: broken off `souls:carriers-apart`); every member then leaves at once.
//! - Upstairs: lifted, carried and set down on the first floor; a restart while it is held sets it down on that floor.

use super::*;

/// The facts' things this file adds: id, parent, pose (mm and mdeg in the parent's frame).
const BEAMS: [(&str, Option<&str>, [i64; 4]); 3] = [
    ("hall-beam", Some("hall/floor-0"), [8_000, 0, -15_000, 0]),
    (
        "upstairs-beam",
        Some("building/floor-1"),
        [3_000, 3_000, -3_300, 0],
    ),
    ("door-beam", None, [0, 0, 34_000, 0]),
];

/// N2's test world ([`world`]) with [`BEAMS`].
fn floors_world(d: &Path) -> String {
    let mut f = json::parse(&world(d)).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let num = |v: i64| json::Value::Int(i128::from(v));
    for (k, v) in top.iter_mut() {
        if let ("things", json::Value::Arr(a)) = (k.as_str(), v) {
            for (id, parent, pose) in BEAMS {
                a.push(json::Value::Obj(vec![
                    ("id".into(), json::Value::s(id)),
                    ("def".into(), json::Value::s("testworld-rack-beam@1")),
                    ("ref".into(), json::Value::s("testworld-rack-beam@1")),
                    (
                        "parent".into(),
                        parent.map_or(json::Value::Null, json::Value::s),
                    ),
                    ("pose".into(), json::Value::Arr(pose.map(num).to_vec())),
                    ("scale_ppm".into(), num(1_000_000)),
                    ("name".into(), json::Value::s("a rack beam")),
                ]));
            }
        }
    }
    f.to_json()
}

/// Where `beam` lies (µm in its parent's frame).
fn beam_mm(id: &str) -> Vec3 {
    let p = BEAMS.iter().find(|b| b.0 == id).unwrap().2;
    Vec3::new(p[0] * 1000, p[1] * 1000, p[2] * 1000)
}

/// Each walks to its place at an end of the beam lying along z at `at` on `on` (Soul 1 north, in front), then Soul 1
/// offers the carry at `offer_at` to Soul 2 and Soul 2 accepts: the carry's activity, or the offer's refusal.
async fn gather_on(
    a: &mut Soul,
    b: &mut Soul,
    dir: &Path,
    on: Id,
    offer_at: Id,
    at: Vec3,
) -> Result<Id, String> {
    let [back, front] = Load::of(&construction("rack_beam.json")).unwrap().places();
    a.send("eden:walk", on, point(Vec3::new(at.x, 0, at.z + front)))
        .await;
    b.send("eden:walk", on, point(Vec3::new(at.x, 0, at.z + back)))
        .await;
    let (wa, wb) = (a.answer().await, b.answer().await);
    wa.expect("Soul 1 walks to its place in front");
    wb.expect("Soul 2 walks to its place behind");
    let partner = body_of(dir, b.id);
    let offered = a
        .act(
            "activity:offer",
            offer_at,
            BTreeMap::from([
                (1, carry_kind(dir)),
                (2, Value::Text(Name::new(FRONT).unwrap())),
                (3, Value::Array(vec![partner.to_value()])),
            ]),
        )
        .await?;
    let carry = carry_made(dir, &offered);
    b.act("activity:accept", carry, BTreeMap::new())
        .await
        .expect("Soul 2 accepts, and the carry starts");
    Ok(carry)
}

/// The node `node` was made under, from the log.
fn made_under(dir: &Path, node: Id) -> Id {
    in_log(dir, |es| {
        es.iter()
            .filter_map(|e| match &e.body {
                Body::Changes(cs) => Some(cs),
                _ => None,
            })
            .flatten()
            .find_map(|c| match &c.change {
                Change::Create { node: n, pose, .. } if *n == node => Some(pose.frame.node),
                _ => None,
            })
    })
}

/// Lift `beam`, walk the front `east` µm east on `on` (the back follows), set it down and leave: where it rests.
async fn carry_on(
    a: &mut Soul,
    b: &mut Soul,
    dir: &Path,
    on: Id,
    carry: Id,
    beam: Id,
    at: Vec3,
    east: i64,
) -> Pose {
    let [_, front] = Load::of(&construction("rack_beam.json")).unwrap().places();
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted by carriers standing on the floor");
    a.act(
        "eden:walk",
        on,
        point(Vec3::new(at.x + east, 0, at.z + front)),
    )
    .await
    .expect("the crew walks on its floor");
    b.act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("set down on the floor");
    for s in [a, b] {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("a leave is always accepted");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    *moves_of(dir, beam).last().expect("the beam was put down")
}

#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_crew_offered_on_the_hall_floor_lifts_walks_and_sets_down_there() {
    let d = scratch("i8784a");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (8, -40), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, beam) = (
        im.nodes["ground"],
        im.nodes["hall/floor-0"],
        im.nodes["hall-beam"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let at = beam_mm("hall-beam");
    // Row 1: offered at the floor the two stand on (main: `child-not-admitted`).
    let carry = gather_on(&mut a, &mut b, &dir, floor, floor, at)
        .await
        .expect("a carry offered at a building's floor is made");
    assert_eq!(made_under(&dir, carry), ground, "the crew's node is on the open ground");
    // Row 2: lifted by carriers on the floor (main: `frame-mismatch`), walked 3 m east and set down on the floor.
    let rest = carry_on(&mut a, &mut b, &dir, floor, carry, beam, at, 3 * M).await;
    drop(served);
    println!("rests: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down on the hall's floor");
    assert!(
        (rest.position.x - (at.x + 3 * M)).abs() < 300_000 && (rest.position.z - at.z).abs() < 300_000,
        "3 m east of where it lay: {:?}",
        rest.position
    );
    assert!(rest.position.y.abs() < 200_000, "on the floor: {:?}", rest.position);
    assert!(broke(&dir).is_empty(), "never broken off: {:?}", broke(&dir));
}

#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_crew_walked_into_a_building_is_held_at_the_doorway_and_its_members_leave_at_once() {
    let d = scratch("i8784b");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (3, 30), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, beam) = (
        im.nodes["ground"],
        im.nodes["hall/floor-0"],
        im.nodes["door-beam"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let at = beam_mm("door-beam");
    let carry = gather_on(&mut a, &mut b, &dir, ground, ground, at)
        .await
        .expect("offered on the open ground");
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted");
    // Row 3: the front walks it through the hall's front door, 10 m inside (main: broken off `souls:carriers-apart`).
    let walked = a
        .act_told_at(
            "eden:walk",
            floor,
            point(Vec3::new(0, 0, -10 * M)),
        )
        .await;
    println!("the walk into the hall: {walked:?}");
    println!("set down: {:?}", broke(&dir));
    let Err((name, words, _)) = walked else {
        panic!("a crew is never walked onto another floor");
    };
    assert_eq!(name, "souls:crew-held-up");
    assert!(words.contains("floor"), "it says why: {words}");
    assert!(broke(&dir).is_empty(), "nothing set down: {:?}", broke(&dir));
    // The last row: every member leaves at once.
    for s in [&mut a, &mut b] {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("a leave is always accepted, at once");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let rest = *moves_of(&dir, beam).last().expect("set down as the crew left");
    drop(served);
    assert_eq!(rest.frame.node, ground, "set down on the open ground, where its crew stood");
}

#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_crew_upstairs_carries_and_sets_down_and_a_restart_sets_it_down_on_that_floor() {
    let d = scratch("i8784c");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (-48, -14), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, beam) = (
        im.nodes["ground"],
        im.nodes["building/floor-1"],
        im.nodes["upstairs-beam"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let at = beam_mm("upstairs-beam");
    let carry = gather_on(&mut a, &mut b, &dir, floor, ground, at)
        .await
        .expect("offered on the open ground");
    let rest = carry_on(&mut a, &mut b, &dir, floor, carry, beam, at, 2 * M).await;
    println!("rests: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down upstairs");
    assert!(
        (rest.position.y - at.y).abs() < 200_000,
        "on the first floor's surface: {:?}",
        rest.position
    );
    // A restart while it is held: set down on that floor, its members free.
    let at = Vec3::new(rest.position.x, at.y, rest.position.z);
    let carry = gather_on(&mut a, &mut b, &dir, floor, ground, at)
        .await
        .expect("offered again");
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted again");
    tokio::time::sleep(Duration::from_secs(2)).await;
    drop(served);
    drop(a);
    drop(b);
    let socket = d.join("t");
    let again = super::hoist::serve_again(&dir, &socket);
    again.line("listening ", 180);
    let end = Instant::now() + Duration::from_secs(30);
    while !broke(&dir).iter().any(|w| w == "souls:world-restarted") {
        assert!(Instant::now() < end, "set down after the restart: {:?}", broke(&dir));
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(3));
    let rest = *moves_of(&dir, beam).last().unwrap();
    println!("after the restart: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down upstairs after the restart");
    assert!(
        (rest.position.y - at.y).abs() < 200_000,
        "on the first floor's surface, supported: {:?}",
        rest.position
    );
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    for s in [&mut a, &mut b] {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("its members are free");
    }
    drop(again);
}

/// Probe (#8784, not kept): the doorway walk on main, then each member's leave with a deadline; the world's own lines.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_probe_leave_after_the_doorway() {
    let d = scratch("i8784p");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (3, 30), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, beam) = (
        im.nodes["ground"],
        im.nodes["hall/floor-0"],
        im.nodes["door-beam"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let at = beam_mm("door-beam");
    let carry = gather_on(&mut a, &mut b, &dir, ground, ground, at).await.unwrap();
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted");
    let walked = a
        .act_told_at("eden:walk", floor, point(Vec3::new(0, 0, -10 * M)))
        .await;
    println!("PROBE walk: {walked:?}; broke {:?}", broke(&dir));
    for (n, s) in [(1, &mut a), (2, &mut b)] {
        s.send("activity:leave", carry, BTreeMap::new()).await;
        let r = tokio::time::timeout(Duration::from_secs(40), s.answer()).await;
        println!("PROBE leave {n}: {r:?}; broke {:?}", broke(&dir));
    }
    let evs: Vec<String> = effects(&dir)
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .map(|ev| ev.name.as_str().to_owned())
        .filter(|n| n.contains("carry") || n.contains("set-down") || n.contains("left") || n.contains("waiting"))
        .collect();
    println!("PROBE events: {evs:?}");
    while let Ok(l) = served.lines.try_recv() {
        if l.contains("worldd:") {
            println!("PROBE world: {l}");
        }
    }
}

/// Probe (#8784, not kept): a beam carried from the open ground through the building's front door (1.5 m, the building
/// turned 33 degrees), on main: the walk's answer, then each member's leave with a deadline.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_probe_leave_after_the_building_door() {
    use replica::pose::Quat;
    let d = scratch("i8784q");
    let turn = Quat::from_yaw_mdeg(testworld::BUILDING_YAW_MDEG).unwrap();
    let origin = Vec3::new(testworld::BUILDING_X * 1000, 0, 0);
    let to_world = |p: Vec3| origin.plus(turn.rotate(p).unwrap()).unwrap();
    let mid = to_world(Vec3::new(-5_000_000, 0, -9_200_000));
    let mut f = json::parse(&world(&d)).unwrap();
    let json::Value::Obj(top) = &mut f else { panic!() };
    let num = |v: i64| json::Value::Int(i128::from(v));
    for (k, v) in top.iter_mut() {
        if let ("things", json::Value::Arr(a)) = (k.as_str(), v) {
            a.push(json::Value::Obj(vec![
                ("id".into(), json::Value::s("bdoor-beam")),
                ("def".into(), json::Value::s("testworld-rack-beam@1")),
                ("ref".into(), json::Value::s("testworld-rack-beam@1")),
                ("parent".into(), json::Value::Null),
                (
                    "pose".into(),
                    json::Value::Arr(
                        [mid.x / 1000, 0, mid.z / 1000, testworld::BUILDING_YAW_MDEG].map(num).to_vec(),
                    ),
                ),
                ("scale_ppm".into(), num(1_000_000)),
                ("name".into(), json::Value::s("a rack beam")),
            ]));
        }
    }
    let facts = f.to_json();
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (-50, -16), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, beam) = (
        im.nodes["ground"],
        im.nodes["building/floor-0"],
        im.nodes["bdoor-beam"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let [back, front] = Load::of(&construction("rack_beam.json")).unwrap().places();
    let end = |along: i64| to_world(Vec3::new(-5_000_000, 0, -9_200_000 + along));
    a.send("eden:walk", ground, point(end(front))).await;
    b.send("eden:walk", ground, point(end(back))).await;
    println!("PROBE2 walks: {:?} {:?}", a.answer().await, b.answer().await);
    let partner = body_of(&dir, b.id);
    let offered = a
        .act(
            "activity:offer",
            ground,
            BTreeMap::from([
                (1, carry_kind(&dir)),
                (2, Value::Text(Name::new(FRONT).unwrap())),
                (3, Value::Array(vec![partner.to_value()])),
            ]),
        )
        .await
        .unwrap();
    let carry = carry_made(&dir, &offered);
    b.act("activity:accept", carry, BTreeMap::new()).await.unwrap();
    println!(
        "PROBE2 lift: {:?}",
        a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())])).await
    );
    let walked = a
        .act_told_at("eden:walk", floor, point(Vec3::new(-4_000_000, 0, -4_500_000)))
        .await;
    println!("PROBE2 walk: {walked:?}; broke {:?}", broke(&dir));
    tokio::time::sleep(Duration::from_secs(2)).await;
    for (n, s) in [(1, &mut a), (2, &mut b)] {
        s.send("activity:leave", carry, BTreeMap::new()).await;
        let r = tokio::time::timeout(Duration::from_secs(40), s.answer()).await;
        println!("PROBE2 leave {n}: {r:?}; broke {:?}", broke(&dir));
    }
    let evs: Vec<String> = effects(&dir)
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .map(|ev| ev.name.as_str().to_owned())
        .filter(|n| n.contains("carry") || n.contains("set-down") || n.contains("left") || n.contains("waiting"))
        .collect();
    println!("PROBE2 events: {evs:?}");
    while let Ok(l) = served.lines.try_recv() {
        if l.contains("worldd:") {
            println!("PROBE2 world: {l}");
        }
    }
}

/// The last row on its own: a carry the world broke off (here a restart) whose load would come down on a third Soul is
/// kept held, judged again each tick (#7259); each member's leave is still answered at once (main: the first leave
/// waited while the Soul stood there, and was never answered).
#[tokio::test(flavor = "multi_thread")]
async fn i8784_after_a_break_off_every_member_leaves_at_once() {
    let d = scratch("i8784d");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (3, 30), &socket, 3);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, beam) = (im.nodes["ground"], im.nodes["door-beam"]);
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let mut c = Soul::connect(&url, souls[2], lineage, &tokens[2]).await;
    let at = beam_mm("door-beam");
    let carry = gather_on(&mut a, &mut b, &dir, ground, ground, at)
        .await
        .expect("offered on the open ground");
    // A third Soul stands over the beam's middle, where it lies low enough to stand over.
    c.act("eden:walk", ground, point(Vec3::new(at.x + 150_000, 0, at.z)))
        .await
        .expect("the third Soul stands by the beam's middle");
    let lifted = a
        .act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await;
    println!("the lift: {lifted:?}");
    tokio::time::sleep(Duration::from_secs(2)).await;
    drop(served);
    drop((a, b, c));
    let socket = d.join("t");
    let again = super::hoist::serve_again(&dir, &socket);
    again.line("listening ", 180);
    tokio::time::sleep(Duration::from_secs(3)).await;
    println!("after the restart: broke {:?}", broke(&dir));
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    for (n, s) in [(1, &mut a), (2, &mut b)] {
        s.send("activity:leave", carry, BTreeMap::new()).await;
        let r = tokio::time::timeout(Duration::from_secs(20), s.answer()).await;
        println!("leave {n}: {r:?}");
        r.unwrap_or_else(|_| panic!("member {n}'s leave was not answered within 20 s"))
            .expect("a leave is always accepted");
    }
    let evs: Vec<String> = effects(&dir)
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .map(|ev| ev.name.as_str().to_owned())
        .filter(|n| n.contains("carry") || n.contains("waiting") || n.contains("left"))
        .collect();
    println!("events: {evs:?}");
    drop(again);
}
