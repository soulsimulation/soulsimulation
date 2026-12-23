//! #8784: two Souls carry a load together on a building's floor, on a served world by their own intents through a real
//! gateway. A crew's node lives on the open ground and never changes parent; its carriers' floor is the frame it works
//! in. N2's test world: a rack beam on the hall's floor (a ground storey), one upstairs in the building (turned 33
//! degrees, its first floor 3 m up), and one on the open ground in front of the hall's front door.
//!
//! - Offered at the hall's floor, the crew is made on the open ground (main: `child-not-admitted`).
//! - Lifted by carriers who stand on that floor, the beam is carried and set down there (main: `frame-mismatch`).
//! - Asked to walk from the open ground onto the hall's floor, the crew's walk is refused as it is asked and told so,
//!   nobody having moved and nothing set down; it then carries on its own floor, sets down, and every member leaves
//!   at once. A rack beam, and a long table.
//! - Upstairs: lifted, carried and set down on the first floor; a restart while it is held sets it down on that floor.
//! - Not a rack: a long table (its grips along its width, not its length) is carried on the hall's floor the same way.

use super::*;

/// The facts' things this file adds: id, parent, pose (mm and mdeg in the parent's frame). Rack beams, and
/// [`TABLE`].
const BEAMS: [(&str, Option<&str>, [i64; 4]); 6] = [
    // #5434: in the building's east room on the ground floor, under the first floor's south room.
    (
        "below-beam",
        Some("building/floor-0"),
        [5_000, 0, -1_500, 0],
    ),
    ("hall-beam", Some("hall/floor-0"), [8_000, 0, -15_000, 0]),
    (
        "upstairs-beam",
        Some("building/floor-1"),
        [3_000, 3_000, -3_300, 0],
    ),
    ("door-beam", None, [0, 0, 34_000, 0]),
    ("hall-table", Some("hall/floor-0"), [-8_000, 0, -15_000, 0]),
    // On the open ground before the hall, east of its front door's line.
    ("door-table", None, [10_000, 0, 30_000, 0]),
];

/// The load that is not a rack part: the furniture entry's long table, its grips at the ends of its length along x.
const TABLE: (&str, &str, &str) = (
    "testworld-long-table@1",
    "eden:long_table",
    "long_table.json",
);

/// A load's entry: the construction entries, else the furniture ones.
fn entry(file: &str) -> json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let p = ["construction", "furniture"]
        .map(|d| root.join(d).join(file))
        .into_iter()
        .find(|p| p.exists())
        .unwrap();
    json::parse(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// Where the two carriers stand to carry the load in `file` lying at `at` with yaw 0: `[back, front]`. A beam lies
/// with its length along z, a table along x (its grips' own axis).
fn ends(file: &str, at: Vec3) -> [Vec3; 2] {
    let [back, front] = Load::of(&entry(file)).unwrap().places();
    match file == TABLE.2 {
        true => [back, front].map(|d| Vec3::new(at.x + d, 0, at.z)),
        false => [back, front].map(|d| Vec3::new(at.x, 0, at.z + d)),
    }
}

/// N2's test world ([`world`]) with [`BEAMS`].
fn floors_world(d: &Path) -> String {
    floors_with_load(d, false)
}

fn floors_with_load(d: &Path, turning: bool) -> String {
    let mut f = json::parse(&world(d)).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/furniture")
            .join(TABLE.2),
        d.join("entries").join(TABLE.2),
    )
    .unwrap();
    let num = |v: i64| json::Value::Int(i128::from(v));
    for (k, v) in top.iter_mut() {
        if let ("kinds", json::Value::Arr(a)) = (k.as_str(), &mut *v) {
            a.push(json::Value::Obj(vec![
                ("ref".into(), json::Value::s(TABLE.0)),
                ("hash".into(), json::Value::s(&"8a".repeat(32))),
                ("name".into(), json::Value::s(TABLE.1)),
                ("form".into(), json::Value::s("point")),
            ]));
        }
        if let ("things", json::Value::Arr(a)) = (k.as_str(), v) {
            for (id, parent, pose) in BEAMS {
                let (def, name) = match id.ends_with("table") {
                    false if turning && id == "upstairs-beam" => {
                        ("testworld-rack-upright@1", "a loose frame")
                    }
                    true => (TABLE.0, "a long table"),
                    false => ("testworld-rack-beam@1", "a rack beam"),
                };
                a.push(json::Value::Obj(vec![
                    ("id".into(), json::Value::s(id)),
                    ("def".into(), json::Value::s(def)),
                    ("ref".into(), json::Value::s(def)),
                    (
                        "parent".into(),
                        parent.map_or(json::Value::Null, json::Value::s),
                    ),
                    ("pose".into(), json::Value::Arr(pose.map(num).to_vec())),
                    ("scale_ppm".into(), num(1_000_000)),
                    ("name".into(), json::Value::s(name)),
                ]));
            }
        }
    }
    f.to_json()
}

/// Where the thing `id` lies (µm in its parent's frame).
fn placed_at(id: &str) -> Vec3 {
    let p = BEAMS.iter().find(|b| b.0 == id).unwrap().2;
    Vec3::new(p[0] * 1000, p[1] * 1000, p[2] * 1000)
}

/// Each walks to its place at an end of the load on `on` (`[back, front]`, [`ends`]; Soul 1 in front), then Soul 1
/// offers the carry at `offer_at` to Soul 2 and Soul 2 accepts: the carry's activity, or the offer's refusal.
async fn gather_on(
    a: &mut Soul,
    b: &mut Soul,
    dir: &Path,
    on: Id,
    offer_at: Id,
    [back, front]: [Vec3; 2],
) -> Result<Id, String> {
    a.send("eden:walk", on, point(front)).await;
    b.send("eden:walk", on, point(back)).await;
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

/// Where each body stands, as the log's last body rows have it: the node it stands on and its point there.
fn stood_on(dir: &Path) -> BTreeMap<Id, (Id, Vec3)> {
    let mut at = BTreeMap::new();
    let bytes = std::fs::read(dir.join("log")).unwrap_or_default();
    for r in sim::log::recover(&bytes)
        .map(|r| r.records)
        .unwrap_or_default()
    {
        let Ok(p) = Part::read(&r) else { continue };
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                at.insert(b, (pose.frame.node, pose.position));
            }
        }
    }
    at
}

/// The motion samples written for node `node`, in order: each said in its parent's frame.
fn samples_of(dir: &Path, node: Id) -> Vec<Pose> {
    effects(dir)
        .into_iter()
        .filter_map(|e| match e.body {
            Body::Changes(cs) => Some(cs),
            _ => None,
        })
        .flatten()
        .filter_map(|c| match c.change {
            Change::Motion(h) if h.node == node => Some(h.pose),
            _ => None,
        })
        .collect()
}

/// `p` moved `by` µm east.
fn east(p: Vec3, by: i64) -> Vec3 {
    Vec3::new(p.x + by, p.y, p.z)
}

/// Lift `beam`, walk the front to `to` on `on` (the back follows), set it down and leave: where it rests.
async fn carry_on(
    a: &mut Soul,
    b: &mut Soul,
    dir: &Path,
    on: Id,
    carry: Id,
    beam: Id,
    to: Vec3,
) -> Pose {
    a.act("carry:lift", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("lifted by carriers standing on the floor");
    a.act("eden:walk", on, point(to))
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
    let at = placed_at("hall-beam");
    // Row 1: offered at the floor the two stand on (main: `child-not-admitted`).
    let carry = gather_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        floor,
        ends("rack_beam.json", at),
    )
    .await
    .expect("a carry offered at a building's floor is made");
    assert_eq!(
        made_under(&dir, carry),
        ground,
        "the crew's node is on the open ground"
    );
    // Row 2: lifted by carriers on the floor (main: `frame-mismatch`), walked 3 m east and set down on the floor.
    let rest = carry_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        carry,
        beam,
        east(ends("rack_beam.json", at)[1], 3 * M),
    )
    .await;
    // #8784 review: carriers on a floor hold their grips there, so a put they would not reach is refused by name (it was
    // let through: no carrier counted as holding). Taken up again where it rests, then put 2.5 m up over the floor.
    let here = Vec3::new(rest.position.x, 0, rest.position.z);
    let again = gather_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        floor,
        ends("rack_beam.json", here),
    )
    .await
    .expect("offered again at the floor");
    a.act("part:take", again, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("taken up as a part, to be put");
    let high = BTreeMap::from([
        (1, floor.to_value()),
        (
            3,
            Value::Array(vec![int(here.x), int(2_500_000), int(here.z)]),
        ),
    ]);
    let put = a.act_told_at("part:put", again, high).await;
    println!("a put out of reach on the floor: {put:?}");
    let Err((name, words, _)) = put else {
        panic!("a put its carriers do not reach is refused");
    };
    // By this name only: the carriers' own reach of their grips (with no carrier counted as holding, as it was, the put
    // is refused by another check, or not at all).
    assert_eq!(name, "part.grip-out-of-reach", "{words}");
    assert!(words.contains("from its grip"), "{words}");
    b.act("carry:set-down", again, BTreeMap::new())
        .await
        .expect("set down");
    drop(served);
    println!("rests: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down on the hall's floor");
    assert!(
        (rest.position.x - (at.x + 3 * M)).abs() < 300_000
            && (rest.position.z - at.z).abs() < 300_000,
        "3 m east of where it lay: {:?}",
        rest.position
    );
    assert!(
        rest.position.y.abs() < 200_000,
        "on the floor: {:?}",
        rest.position
    );
    assert!(
        broke(&dir).is_empty(),
        "never broken off: {:?}",
        broke(&dir)
    );
}

/// A crew lifts the load `id` (its entry `file`) on the open ground before the hall and its front asks to walk it onto
/// the hall's floor: the walk is refused as it is asked (`carry-goal-on-another-floor`), nobody having moved, nothing set
/// down, its words bounded and saying what the load can do where it is. The crew then does what the words say: it
/// carries the load to `on`, a point of the open ground (a walk that is not refused), and (`set_down`) sets it down there, or every member leaves
/// at once.
async fn refused_at_the_ask(tag: &str, id: &str, file: &str, on: Vec3, set_down: bool) {
    refused_as_asked(tag, id, file, on, set_down, false).await;
}

/// [`refused_at_the_ask`]; with `apart`, before the lift the back first steps into the hall: a lift, and a take, by
/// members on two floors are refused `carry-floors-apart`, and the back walks back to its place.
async fn refused_as_asked(tag: &str, id: &str, file: &str, on: Vec3, set_down: bool, apart: bool) {
    let d = scratch(tag);
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (3, 30), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, load) = (im.nodes["ground"], im.nodes["hall/floor-0"], im.nodes[id]);
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let carry = gather_on(
        &mut a,
        &mut b,
        &dir,
        ground,
        ground,
        ends(file, placed_at(id)),
    )
    .await
    .expect("offered on the open ground");
    if apart {
        let places = ends(file, placed_at(id));
        b.act("eden:walk", floor, point(Vec3::new(0, 0, -18 * M)))
            .await
            .expect("the back steps into the hall");
        let apart = a
            .act_told_at("carry:lift", carry, BTreeMap::from([(1, load.to_value())]))
            .await;
        println!("a lift on two floors: {apart:?}");
        let Err((name, words, _)) = apart else {
            panic!("never lifted by members on two floors");
        };
        assert_eq!(name, "carry-floors-apart");
        assert!(
            words.len() <= 240 && words.contains("next: walk"),
            "{words}"
        );
        // A take lifts its part as a lift does: the same refusal.
        let taken = a
            .act_told_at("part:take", carry, BTreeMap::from([(1, load.to_value())]))
            .await;
        println!("a take on two floors: {taken:?}");
        let Err((name, words, _)) = taken else {
            panic!("never taken by members on two floors");
        };
        assert_eq!(name, "carry-floors-apart", "{words}");
        b.act("eden:walk", ground, point(places[0]))
            .await
            .expect("the back walks back to its place");
    }
    a.act("carry:lift", carry, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted");
    let bodies = [body_of(&dir, a.id), body_of(&dir, b.id)];
    let before = stood_on(&dir);
    let held = moves_of(&dir, load).len();
    // The front asks to walk it through the hall's front door, 10 m inside.
    let walked = a
        .act_told_at("eden:walk", floor, point(Vec3::new(0, 0, -10 * M)))
        .await;
    println!("the walk into the hall: {walked:?}");
    println!("set down: {:?}", broke(&dir));
    let Err((name, words, _)) = walked else {
        panic!("a crew is never walked onto another floor");
    };
    assert_eq!(name, "carry-goal-on-another-floor", "{words}");
    assert!(words.contains("another floor"), "it says why: {words}");
    assert!(
        words.contains(&replica::world_model::show(floor)),
        "it names the floor its way goes onto: {words}"
    );
    // Bounded, and a next step in the client's own words: set down, or carried to a point on its own floor.
    assert!(words.len() <= 240, "{} bytes: {words}", words.len());
    assert!(
        words.contains("; next: carry set-down ")
            && words.contains(", or carry to ")
            && !words.contains(" here"),
        "a next step: {words}"
    );
    assert!(
        broke(&dir).is_empty(),
        "nothing set down: {:?}",
        broke(&dir)
    );
    // Refused as it was asked: nobody has gone toward the door, then or a second later.
    let at_once = stood_on(&dir);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let later = stood_on(&dir);
    for body in bodies {
        let (n0, p0) = before[&body];
        for (n1, p1) in [at_once[&body], later[&body]] {
            assert_eq!((n0, n1), (ground, ground), "on the open ground still");
            assert!(
                (p1.x - p0.x).abs() <= 20_000 && (p1.z - p0.z).abs() <= 20_000,
                "stood where it stood: {p0:?} then {p1:?}"
            );
        }
    }
    assert_eq!(moves_of(&dir, load).len(), held, "held, as it was lifted");
    // What the words say can be done is done: carried to a point of its own floor.
    a.act_told_at("eden:walk", ground, point(on))
        .await
        .expect("carried on the open ground");
    let carried = stood_on(&dir);
    let ((_, p0), (n1, p1)) = (before[&bodies[0]], carried[&bodies[0]]);
    assert_eq!(n1, ground);
    assert!(
        (p1.x - p0.x).abs() + (p1.z - p0.z).abs() >= M,
        "the front walked on: {p0:?} then {p1:?}"
    );
    if set_down {
        b.act("carry:set-down", carry, BTreeMap::new())
            .await
            .expect("set down where it is");
    }
    // Every member leaves at once.
    for s in [&mut a, &mut b] {
        s.act("activity:leave", carry, BTreeMap::new())
            .await
            .expect("a leave is always accepted, at once");
    }
    let end = Instant::now() + Duration::from_secs(30);
    while moves_of(&dir, load).len() <= held {
        assert!(Instant::now() < end, "the load comes down");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let rest = *moves_of(&dir, load).last().unwrap();
    drop(served);
    assert_eq!(
        rest.frame.node, ground,
        "set down on the open ground, where its crew stood"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_crew_asked_to_walk_into_a_building_is_refused_as_it_asks_and_its_members_leave_at_once()
 {
    refused_as_asked(
        "i8784b",
        "door-beam",
        "rack_beam.json",
        // On the door's own line, 1.9 m before it: a way that stays on its floor is walked, however near a doorway.
        Vec3::new(0, 0, 40 * M),
        false,
        true,
    )
    .await;
}

/// Not a rack's part: a long table before the hall, the same way, then set down where the words say it can be.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_long_table_asked_into_a_building_is_refused_as_it_is_asked_and_set_down_outside() {
    refused_at_the_ask(
        "i8784g",
        "door-table",
        TABLE.2,
        Vec3::new(16 * M, 0, 30 * M),
        true,
    )
    .await;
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
    let at = placed_at("upstairs-beam");
    let carry = gather_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        ground,
        ends("rack_beam.json", at),
    )
    .await
    .expect("offered on the open ground");
    let rest = carry_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        carry,
        beam,
        east(ends("rack_beam.json", at)[1], 2 * M),
    )
    .await;
    println!("rests: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down upstairs");
    // The crew's node, said on the open ground, is where its carriers held it upstairs: read back into the first
    // floor's frame, every sample is between where they stood, from the lift to the set-down, over that floor.
    let samples = samples_of(&dir, carry);
    let x = sim::ground::scene::xform_to(
        &im.tree,
        im.tree.handle(floor).unwrap(),
        im.tree.handle(ground).unwrap(),
    )
    .unwrap();
    let [back, front] = ends("rack_beam.json", at);
    let mid_z = (back.z + front.z) / 2;
    assert!(samples.len() > 10, "{} samples", samples.len());
    for s in &samples {
        assert_eq!(s.frame.node, ground, "said on the open ground");
        let (p, _) = sim::activity::carry::back_onto(&x, s.position, s.orientation).unwrap();
        assert!(
            p.x >= at.x - 600_000
                && p.x <= at.x + 2 * M + 600_000
                && (p.z - mid_z).abs() <= 600_000
                && p.y >= at.y - 100_000
                && p.y <= at.y + 1_500_000,
            "a sample off its carriers upstairs: {p:?} (they stood from {back:?} and {front:?}, 2 m east)"
        );
    }
    assert!(
        (rest.position.y - at.y).abs() < 200_000,
        "on the first floor's surface: {:?}",
        rest.position
    );
    // A restart while it is held: set down on that floor, its members free.
    let at = Vec3::new(rest.position.x, at.y, rest.position.z);
    let before = moves_of(&dir, beam).len();
    let carry = gather_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        ground,
        ends("rack_beam.json", at),
    )
    .await
    .expect("offered again");
    // Taken up as a part this time: a take keeps its floor on the crew's node as a lift does, and the restart reads
    // only that, never where the members stand.
    a.act("part:take", carry, BTreeMap::from([(1, beam.to_value())]))
        .await
        .expect("taken up again");
    tokio::time::sleep(Duration::from_secs(2)).await;
    drop(served);
    drop(a);
    drop(b);
    let socket = d.join("t");
    let again = super::hoist::serve_again(&dir, &socket);
    again.line("listening ", 180);
    let end = Instant::now() + Duration::from_secs(30);
    while !broke(&dir).iter().any(|w| w == "souls:world-restarted") {
        assert!(
            Instant::now() < end,
            "set down after the restart: {:?}",
            broke(&dir)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let end = Instant::now() + Duration::from_secs(30);
    while moves_of(&dir, beam).len() < before + 2 {
        assert!(
            Instant::now() < end,
            "lifted, then set down after the restart"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let rest = *moves_of(&dir, beam).last().unwrap();
    println!("after the restart: {rest:?}");
    assert_eq!(
        rest.frame.node, floor,
        "set down upstairs after the restart"
    );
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

/// #5434: a member apart from the crew, in a real carry. Two carry a beam in the building's east room; a third Soul
/// stands on the first floor right over the beam and joins the crew as the carry's `stay` (main: the carry has no
/// such role). The crew still lifts, walks and sets down as a crew of two: its node stays between the two below from
/// the lift to the set-down (a third member read as a carrier would be its side, its place beside the load 3 m under
/// its feet), the one above is never moved, and all three leave.
#[tokio::test(flavor = "multi_thread")]
async fn i5434_a_stay_on_the_floor_above_joins_and_the_two_below_carry_as_front_and_back() {
    let d = scratch("i5434");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (-48, -14), &socket, 3);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (below, above, beam) = (
        im.nodes["building/floor-0"],
        im.nodes["building/floor-1"],
        im.nodes["below-beam"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let mut c = Soul::connect(&url, souls[2], lineage, &tokens[2]).await;
    let at = placed_at("below-beam");
    c.act("eden:walk", above, point(at))
        .await
        .expect("Soul 3 walks upstairs, over the beam");
    let carry = gather_on(
        &mut a,
        &mut b,
        &dir,
        below,
        below,
        ends("rack_beam.json", at),
    )
    .await
    .expect("offered on the ground floor");
    let stay = body_of(&dir, c.id);
    let stood = stood_on(&dir)[&stay];
    println!("the stay stands at {stood:?}");
    assert_eq!(stood.0, above, "the third Soul is on the first floor");
    let role = Value::Text(Name::new("mars:stay").unwrap());
    c.act("activity:join", carry, BTreeMap::from([(1, role)]))
        .await
        .expect("one on the floor above joins as a stay");
    let rest = carry_on(
        &mut a,
        &mut b,
        &dir,
        below,
        carry,
        beam,
        east(ends("rack_beam.json", at)[1], M / 2),
    )
    .await;
    println!("rests: {rest:?}");
    assert_eq!(rest.frame.node, below, "set down on the ground floor");
    assert!(
        rest.position.y.abs() < 200_000,
        "on the ground floor's surface: {:?}",
        rest.position
    );
    // The crew's node, read back into the ground floor's frame: between the two below at every sample.
    let samples = samples_of(&dir, carry);
    let ground = made_under(&dir, carry);
    let x = sim::ground::scene::xform_to(
        &im.tree,
        im.tree.handle(below).unwrap(),
        im.tree.handle(ground).unwrap(),
    )
    .unwrap();
    assert!(samples.len() > 5, "{} samples", samples.len());
    for s in &samples {
        let (p, _) = sim::activity::carry::back_onto(&x, s.position, s.orientation).unwrap();
        assert!(
            p.x >= at.x - 600_000
                && p.x <= at.x + M / 2 + 600_000
                && (p.z - at.z).abs() <= 600_000
                && p.y >= -100_000
                && p.y <= 1_500_000,
            "a sample off its two carriers below: {p:?} (the beam lay at {at:?})"
        );
    }
    let after = stood_on(&dir)[&stay];
    let moved = (after.1.x - stood.1.x).abs() + (after.1.z - stood.1.z).abs();
    assert!(
        after.0 == above && moved < 100_000,
        "the one above was never moved: {stood:?} to {after:?}"
    );
    c.act("activity:leave", carry, BTreeMap::new())
        .await
        .expect("the stay's leave is accepted");
    drop(served);
}

/// The last row on its own: a carry the world broke off (here a restart) whose load would come down on a third Soul is
/// kept held, judged again each tick (#7259); each member's leave is still answered at once.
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
    let at = placed_at("door-beam");
    let carry = gather_on(
        &mut a,
        &mut b,
        &dir,
        ground,
        ground,
        ends("rack_beam.json", at),
    )
    .await
    .expect("offered on the open ground");
    // A third Soul stands over the beam's middle, where it lies low enough to stand over.
    c.act(
        "eden:walk",
        ground,
        point(Vec3::new(at.x + 150_000, 0, at.z)),
    )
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
    assert!(
        evs.iter().any(|n| n == "souls:set-down-waiting"),
        "the restart's set-down was kept for the Soul under the load"
    );
    drop(again);
}

/// Racks first, never racks only: a long table on the hall's floor, offered at the floor, lifted, carried 3 m east (along
/// its own length) and set down on the floor (main: `child-not-admitted`, then `frame-mismatch`).
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_long_table_is_carried_on_the_hall_floor_as_a_beam_is() {
    let d = scratch("i8784t");
    let facts = floors_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (-8, -40), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, table) = (
        im.nodes["ground"],
        im.nodes["hall/floor-0"],
        im.nodes["hall-table"],
    );
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let at = placed_at("hall-table");
    let at_ends = ends(TABLE.2, at);
    let carry = gather_on(&mut a, &mut b, &dir, floor, floor, at_ends)
        .await
        .expect("a carry offered at a building's floor is made");
    assert_eq!(
        made_under(&dir, carry),
        ground,
        "the crew's node is on the open ground"
    );
    let rest = carry_on(
        &mut a,
        &mut b,
        &dir,
        floor,
        carry,
        table,
        east(at_ends[1], 3 * M),
    )
    .await;
    drop(served);
    println!("rests: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down on the hall's floor");
    assert!(
        (rest.position.x - (at.x + 3 * M)).abs() < 300_000
            && (rest.position.z - at.z).abs() < 300_000,
        "3 m east of where it stood: {:?}",
        rest.position
    );
    assert!(
        rest.position.y.abs() < 200_000,
        "on the floor: {:?}",
        rest.position
    );
    assert!(
        broke(&dir).is_empty(),
        "never broken off: {:?}",
        broke(&dir)
    );
}

/// The turn is short, and on a slow machine the lift can be over before the world is stopped (#9548): then nothing was
/// interrupted, and the case is tried again in a new world.
#[tokio::test(flavor = "multi_thread")]
async fn i9359_a_turn_upstairs_returns_to_the_same_face_on_the_rotated_floor() {
    for n in 1..=6 {
        let reached = stopped_in_a_turn_upstairs(n).await;
        if reached {
            return;
        }
        println!(
            "#9548: try {n}: the lift was over before the world was stopped, so it is set up again"
        );
    }
    panic!("the world was never stopped during the lift");
}

/// Try `n` of the case above: false, with nothing checked, when the lift was over before the world was stopped.
async fn stopped_in_a_turn_upstairs(n: u32) -> bool {
    let d = scratch(&format!("i9359-rot-{n}"));
    let facts = floors_with_load(&d, true);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, (-48, -14), &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let (ground, floor, board) = (
        im.nodes["ground"],
        im.nodes["building/floor-1"],
        im.nodes["upstairs-beam"],
    );
    let original = im
        .tree
        .node(im.tree.handle(board).unwrap())
        .unwrap()
        .place()
        .unwrap();

    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let mut a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let mut b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    let at = placed_at("upstairs-beam");
    let positions = Load::of(&entry("rack_upright.json"))
        .unwrap()
        .places()
        .map(|d| Vec3::new(at.x + d, 0, at.z));
    let crew = gather_on(&mut a, &mut b, &dir, floor, ground, positions)
        .await
        .unwrap();
    a.act("carry:lift", crew, BTreeMap::from([(1, board.to_value())]))
        .await
        .unwrap();
    let start = Instant::now();
    while samples_of(&dir, crew).len() < 5 {
        assert!(start.elapsed() < Duration::from_secs(4));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    drop(served);
    drop(a);
    drop(b);
    let over = |ev: &replica::effects::Event| {
        ev.name.as_str() == "souls:carry-track"
            && ev.fields.get(&1) == Some(&crew.to_value())
            && matches!(ev.fields.get(&3), Some(Value::Text(t)) if t.as_str() == "souls:lifted")
    };
    if effects(&dir)
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .any(over)
    {
        return false;
    }
    let samples = samples_of(&dir, crew);
    let [_, x, _, z] = samples.last().unwrap().orientation.parts();
    assert!(x != 0 || z != 0, "interrupted in the turn");
    assert_ne!(samples.first(), samples.last());
    let again = super::hoist::serve_again(&dir, &d.join("t"));
    again.line("listening ", 180);
    let start = Instant::now();
    while moves_of(&dir, board).len() < 2 && start.elapsed() < Duration::from_secs(6) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let end = *moves_of(&dir, board).last().unwrap();
    assert_eq!(moves_of(&dir, board).len(), 2, "one pickup and one release");
    assert_eq!(end.support, original.support);
    assert_eq!(end.frame.node, floor);
    assert_eq!(
        (end.position, end.orientation),
        (original.position, original.orientation)
    );
    true
}
