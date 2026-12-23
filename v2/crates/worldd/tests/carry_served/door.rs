//! #8784, what #9111 left: a crew carries a load from the open ground through a ground-storey door and out again, on a
//! served world by its Souls' own intents through a real gateway. The crew's node stays on the open ground; the carry's
//! working frame changes once, when its last member has crossed; stairs and upper storeys are not carried on.
//!
//! N2's test world: the hall's front door (2.4 m wide, in the wall 42 m north of the origin) and its side door (0.9 m,
//! in its east wall). On main a crew walked at a door is held there (`souls:crew-held-up`, "another floor"), so every
//! case here but the jamb's fails on main at its first walk through a door.
//!
//! - A rack beam (2.74 m, longer than the door is wide) is carried in, set down on the hall's floor, and carried out.
//! - Not a rack part: a long table the same way.
//! - A jamb stops the load: a plywood sheet (1.22 m wide) at the 0.9 m side door is held outside and the walk says
//!   what it met, nothing set down, no part of it through the wall. Main does this already (`souls:carry-blocked`);
//!   the case is here so that a door that lets a crew through keeps it.
//! - A restart in each phase (the front through and the back not, going in; both inside; the front out and the back
//!   not, going out) leaves the load down on the floor under it and its members free, and it is lifted again.
//! - A leave of the back with the front through: accepted, the load comes down where it is, and it is lifted again.

use super::*;
use testworld::{HALL_DEPTH, HALL_WIDTH, HALL_Z, WALL};

/// A load that is not a rack part: the furniture entry's long table, its grips at the ends of its length along x.
const TABLE: (&str, &str, &str) = (
    "testworld-long-table@1",
    "eden:long_table",
    "long_table.json",
);
/// A load wider than the side door: a plywood sheet, 1.83 m long along x and 1.22 m wide.
const SHEET: (&str, &str, &str) = (
    "testworld-plywood-sheet@1",
    "mars:plywood_sheet",
    "plywood_sheet.json",
);
const BEAM: &str = "rack_beam.json";

/// The things this file adds, all on the open ground: id, kind, entry, pose (mm and mdeg), and the way the + end of
/// its length points on the plan (x, z).
const THINGS: [(&str, &str, &str, [i64; 4], [i64; 2]); 3] = [
    // In line with the front door, 8 m before it, lying along z.
    (
        "door-beam",
        "testworld-rack-beam@1",
        BEAM,
        [0, 0, 34_000, 0],
        [0, 1],
    ),
    // On the door's line, 12 m before it, turned a quarter so its length lies along z (its ends are alike).
    (
        "door-table",
        TABLE.0,
        TABLE.2,
        [0, 0, 30_000, 90_000],
        [0, 1],
    ),
    // East of the side door, turned half round: its + end points west, at the door.
    (
        "door-sheet",
        SHEET.0,
        SHEET.2,
        [22_000, 0, 72_000, 180_000],
        [-1, 0],
    ),
];

/// World z of the middle of the hall's front wall, µm: north of it is the hall's floor.
const FRONT_WALL: i64 = (HALL_Z - HALL_DEPTH / 2 - WALL / 2) * 1000;
/// World x of the outer face of the hall's east wall, µm.
const EAST_FACE: i64 = (HALL_WIDTH / 2 + WALL) * 1000;

fn thing(id: &str) -> (&'static str, Vec3, [i64; 2]) {
    let t = THINGS.iter().find(|t| t.0 == id).unwrap();
    (t.2, Vec3::new(t.3[0] * 1000, 0, t.3[2] * 1000), t.4)
}

fn load_entry(file: &str) -> json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let p = ["construction", "furniture"]
        .map(|d| root.join(d).join(file))
        .into_iter()
        .find(|p| p.exists())
        .unwrap();
    json::parse(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// Where the two carriers stand at the load of `file` whose middle is `at`, its + end pointing `along`:
/// `[back, front]`, the front at the + end.
fn ends_at(file: &str, at: Vec3, along: [i64; 2]) -> [Vec3; 2] {
    let [back, front] = Load::of(&load_entry(file)).unwrap().places();
    [back, front].map(|d| Vec3::new(at.x + d * along[0], 0, at.z + d * along[1]))
}

/// A point of the open ground, said on the hall's floor.
fn indoors(p: Vec3) -> Vec3 {
    Vec3::new(p.x, 0, p.z - HALL_Z * 1000)
}

/// N2's test world ([`world`]) with [`THINGS`].
fn door_world(d: &Path) -> String {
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
            for (hash, kind) in [("8a", TABLE), ("8b", SHEET)] {
                a.push(json::Value::Obj(vec![
                    ("ref".into(), json::Value::s(kind.0)),
                    ("hash".into(), json::Value::s(&hash.repeat(32))),
                    ("name".into(), json::Value::s(kind.1)),
                    ("form".into(), json::Value::s("point")),
                ]));
            }
        }
        if let ("things", json::Value::Arr(a)) = (k.as_str(), v) {
            for (id, def, _, pose, _) in THINGS {
                a.push(json::Value::Obj(vec![
                    ("id".into(), json::Value::s(id)),
                    ("def".into(), json::Value::s(def)),
                    ("ref".into(), json::Value::s(def)),
                    ("parent".into(), json::Value::Null),
                    ("pose".into(), json::Value::Arr(pose.map(num).to_vec())),
                    ("scale_ppm".into(), num(1_000_000)),
                    ("name".into(), json::Value::s(id)),
                ]));
            }
        }
    }
    f.to_json()
}

/// A served world with two Souls connected, and one load of [`THINGS`].
struct Site {
    d: PathBuf,
    dir: PathBuf,
    souls: Vec<Id>,
    served: Served,
    ground: Id,
    floor: Id,
    lineage: Scope,
    load: Id,
    a: Soul,
    b: Soul,
}

async fn site(tag: &str, born: (i64, i64), load: &str) -> Site {
    let d = scratch(tag);
    let facts = door_world(&d);
    let socket = d.join("s");
    let (dir, souls, served) = seed_and_serve(&d, &facts, born, &socket, 2);
    served.line("listening ", 180);
    let im = import_eden::load(&facts).unwrap();
    let lineage = im.nodes["world"].scope();
    let (url, tokens) = gateway(&socket, &souls).await;
    let a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    Site {
        d,
        dir,
        souls,
        served,
        ground: im.nodes["ground"],
        floor: im.nodes["hall/floor-0"],
        lineage,
        load: im.nodes[load],
        a,
        b,
    }
}

/// The world stopped and served again on its folder, its Souls connected anew: the restart's set-down of a riding
/// load is in the log (`souls:world-restarted`).
async fn restarted(s: Site) -> Site {
    let Site {
        d,
        dir,
        souls,
        served,
        ground,
        floor,
        lineage,
        load,
        a,
        b,
    } = s;
    drop(served);
    drop((a, b));
    let socket = d.join("t");
    let served = super::hoist::serve_again(&dir, &socket);
    served.line("listening ", 180);
    let end = Instant::now() + Duration::from_secs(30);
    while !broke(&dir).iter().any(|w| w == "souls:world-restarted") {
        assert!(
            Instant::now() < end,
            "the riding load is set down after the restart: {:?}",
            broke(&dir)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let (url, tokens) = gateway(&socket, &souls).await;
    let a = Soul::connect(&url, souls[0], lineage, &tokens[0]).await;
    let b = Soul::connect(&url, souls[1], lineage, &tokens[1]).await;
    Site {
        d,
        dir,
        souls,
        served,
        ground,
        floor,
        lineage,
        load,
        a,
        b,
    }
}

/// Where each body stands, as the log's last body rows have it: the node it stands on and its point there.
fn stands(dir: &Path) -> BTreeMap<Id, (Id, Vec3)> {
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

/// The node `node` was made under, from the log.
fn parent_of(dir: &Path, node: Id) -> Id {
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

/// The motion samples written for `node`, in order.
fn samples(dir: &Path, node: Id) -> Vec<Pose> {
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

/// `front` and `back` each walk to their place (a node and a point on it), then `front` offers the carry at
/// `offer_at` to `back`, who accepts: the carry's activity, or the offer's refusal.
async fn gather(
    front: &mut Soul,
    back: &mut Soul,
    dir: &Path,
    offer_at: Id,
    [back_at, front_at]: [(Id, Vec3); 2],
) -> Result<Id, String> {
    front.send("eden:walk", front_at.0, point(front_at.1)).await;
    back.send("eden:walk", back_at.0, point(back_at.1)).await;
    let (wf, wb) = (front.answer().await, back.answer().await);
    wf.expect("the front walks to its place");
    wb.expect("the back walks to its place");
    let partner = body_of(dir, back.id);
    let offered = front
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
    back.act("activity:accept", carry, BTreeMap::new())
        .await
        .expect("the back accepts, and the carry starts");
    Ok(carry)
}

/// A place of the open ground with the node a body stands on there: the hall's floor north of its front wall.
fn place(s: &Site, p: Vec3) -> (Id, Vec3) {
    match p.z > FRONT_WALL {
        true => (s.floor, indoors(p)),
        false => (s.ground, p),
    }
}

/// Where `pose` is on the open ground: a pose on the hall's floor carried out of its frame.
fn outdoors(s: &Site, pose: &Pose) -> Vec3 {
    match pose.frame.node == s.floor {
        true => Vec3::new(
            pose.position.x,
            pose.position.y,
            pose.position.z + HALL_Z * 1000,
        ),
        false => pose.position,
    }
}

/// The load's last change of parent once it has `n` of them, within 30 s: where it was last put.
fn put_down(s: &Site, n: usize) -> Pose {
    let end = Instant::now() + Duration::from_secs(30);
    while moves_of(&s.dir, s.load).len() < n {
        assert!(
            Instant::now() < end,
            "the load is put down: {} of {n} changes of parent",
            moves_of(&s.dir, s.load).len()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    *moves_of(&s.dir, s.load).last().unwrap()
}

/// Waits until the body of `ahead` stands on `on` while the body of `behind` stands on `off`: the crew is split by the
/// door. Where both stand then.
fn split(s: &Site, ahead: Id, behind: Id, on: Id, off: Id) -> [(Id, Vec3); 2] {
    let (f, b) = (body_of(&s.dir, ahead), body_of(&s.dir, behind));
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let at = stands(&s.dir);
        if let (Some(x), Some(y)) = (at.get(&f), at.get(&b))
            && x.0 == on
            && y.0 == off
        {
            return [*x, *y];
        }
        assert!(
            Instant::now() < end,
            "the front never went through the door with the back still on the other side (main: the crew is held \
             at the doorway): front {:?}, back {:?}, set down {:?}",
            at.get(&f),
            at.get(&b),
            broke(&s.dir)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Both leave the crew, each answered within 20 s.
async fn both_leave(s: &mut Site, carry: Id) {
    for (n, soul) in [(1, &mut s.a), (2, &mut s.b)] {
        soul.send("activity:leave", carry, BTreeMap::new()).await;
        let r = tokio::time::timeout(Duration::from_secs(20), soul.answer()).await;
        println!("leave {n}: {r:?}");
        r.unwrap_or_else(|_| panic!("member {n}'s leave was not answered within 20 s"))
            .expect("a leave is always accepted");
    }
}

/// The load lies supported where `rest` says: on the open ground or the hall's floor, at its surface, and in the front
/// door's opening or clear of the front wall (never in the wall beside the door).
fn supported(s: &Site, rest: &Pose) {
    assert!(
        rest.frame.node == s.ground || rest.frame.node == s.floor,
        "down on the open ground or the hall's floor: {rest:?}"
    );
    assert!(
        rest.position.y.abs() < 200_000,
        "at the surface of the floor under it: {rest:?}"
    );
    let p = outdoors(s, rest);
    assert!(
        p.x.abs() < 1_100_000,
        "on the door's line, in no wall: {p:?}"
    );
}

/// The next step that works, after a load was put down at or near the door with its crew gone: two take it up where
/// it lies along z (`a` at its north end, in front), carry it 10 m into the hall and set it down on the hall's floor.
async fn taken_on_in(s: &mut Site, rest: &Pose) {
    let dir = s.dir.clone();
    let p = outdoors(s, rest);
    let [south, north] = ends_at(BEAM, Vec3::new(p.x, 0, p.z), [0, 1]);
    let places = [place(s, south), place(s, north)];
    println!("taken up again from {places:?}");
    let (ground, floor, load) = (s.ground, s.floor, s.load);
    let before = moves_of(&dir, load).len();
    let carry = gather(&mut s.a, &mut s.b, &dir, ground, places)
        .await
        .expect("offered again");
    s.a.act("carry:lift", carry, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted again where it lies, by members either side of the door or on one floor");
    s.a.act("eden:walk", floor, point(Vec3::new(0, 0, -10 * M)))
        .await
        .expect("carried on into the hall");
    s.b.act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("set down in the hall");
    both_leave(s, carry).await;
    let rest = put_down(s, before + 2);
    println!("rests at last: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down on the hall's floor");
    assert!(rest.position.y.abs() < 200_000, "on the floor: {rest:?}");
}

/// In through the hall's front door, set down inside, and out again: the load `id` of [`THINGS`], its crew born at
/// `born`. A load not on the door's line is first carried onto it (`via`, a point of the open ground for the front).
async fn in_and_out(tag: &str, id: &str, born: (i64, i64), via: Option<Vec3>) {
    let (file, at, along) = thing(id);
    let mut s = site(tag, born, id).await;
    let dir = s.dir.clone();
    let (ground, floor, load) = (s.ground, s.floor, s.load);
    let [back, front] = ends_at(file, at, along);
    let reach = Load::of(&load_entry(file)).unwrap().places()[1];
    let carry = gather(
        &mut s.a,
        &mut s.b,
        &dir,
        ground,
        [(ground, back), (ground, front)],
    )
    .await
    .expect("offered on the open ground");
    s.a.act("carry:lift", carry, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted on the open ground");
    if let Some(via) = via {
        s.a.act("eden:walk", ground, point(via))
            .await
            .expect("carried onto the door's line");
    }
    // In: the front walks 10 m into the hall (main: `souls:crew-held-up`, "another floor").
    let inside = Vec3::new(0, 0, -10 * M);
    let walked = s.a.act_told_at("eden:walk", floor, point(inside)).await;
    println!("the walk in: {walked:?}; set down: {:?}", broke(&dir));
    walked.expect("the crew walks its load in through the door");
    let at_rest = stands(&dir);
    for soul in [s.a.id, s.b.id] {
        let (on, p) = at_rest[&body_of(&dir, soul)];
        assert_eq!(on, floor, "both carriers stand on the hall's floor: {p:?}");
    }
    s.b.act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("set down in the hall");
    both_leave(&mut s, carry).await;
    let rest = put_down(&s, 2);
    println!("rests inside: {rest:?}");
    assert_eq!(rest.frame.node, floor, "set down on the hall's floor");
    assert!(
        rest.position.y.abs() < 200_000
            && rest.position.x.abs() < 600_000
            && (rest.position.z - (inside.z - reach)).abs() < 600_000,
        "on the floor, behind where its front carrier stood: {:?}",
        rest.position
    );
    // The crew's node never left the open ground: made there, and every sample said there.
    assert_eq!(
        parent_of(&dir, carry),
        ground,
        "the crew's node is on the open ground"
    );
    let said = samples(&dir, carry);
    assert!(said.len() > 10, "{} samples", said.len());
    for p in &said {
        assert_eq!(p.frame.node, ground, "said on the open ground");
        // No jump: a carried load is at carrying height or lower, never above a carrier's reach, and on the door's
        // line all the way from the line to the hall.
        assert!(
            p.position.y > -100_000 && p.position.y < 2_000_000,
            "a sample off its carriers: {:?}",
            p.position
        );
        if (p.position.z - FRONT_WALL).abs() < 500_000 {
            assert!(
                p.position.x.abs() < 600_000,
                "through the door's opening, not its wall: {:?}",
                p.position
            );
        }
    }
    // Out: taken up where it lies along z, the front now at its south end, and carried out to the open ground.
    let here = Vec3::new(rest.position.x, 0, rest.position.z);
    let [south, north] = ends_at(file, here, [0, 1]);
    let again = gather(
        &mut s.b,
        &mut s.a,
        &dir,
        floor,
        [(floor, north), (floor, south)],
    )
    .await
    .expect("offered at the hall's floor");
    s.b.act("carry:lift", again, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted on the hall's floor");
    let outside = Vec3::new(0, 0, 34 * M);
    let walked = s.b.act_told_at("eden:walk", ground, point(outside)).await;
    println!("the walk out: {walked:?}; set down: {:?}", broke(&dir));
    walked.expect("the crew walks its load out through the door");
    let at_rest = stands(&dir);
    for soul in [s.a.id, s.b.id] {
        let (on, p) = at_rest[&body_of(&dir, soul)];
        assert_eq!(on, ground, "both carriers stand on the open ground: {p:?}");
    }
    s.a.act("carry:set-down", again, BTreeMap::new())
        .await
        .expect("set down on the open ground");
    both_leave(&mut s, again).await;
    let rest = put_down(&s, 4);
    println!("rests outside: {rest:?}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (set_down, follows) = (broke(&dir), open_follows(&dir));
    drop(s);
    assert_eq!(rest.frame.node, ground, "set down on the open ground");
    assert!(
        rest.position.y.abs() < 200_000
            && rest.position.x.abs() < 600_000
            && (rest.position.z - (outside.z + reach)).abs() < 600_000,
        "on the ground, behind where its front carrier stood: {:?}",
        rest.position
    );
    assert!(set_down.is_empty(), "never broken off: {set_down:?}");
    assert_eq!(
        follows, 0,
        "no follow is left open once the carries are over"
    );
}

/// The long part: a rack beam 2.74 m long through the 2.4 m door, in and out.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_beam_is_carried_in_through_the_halls_door_set_down_inside_and_carried_out() {
    in_and_out("i8784da", "door-beam", (3, 30), None).await;
}

/// Racks first, never racks only: a long table, in and out.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_long_table_is_carried_in_through_the_halls_door_and_out() {
    in_and_out("i8784db", "door-table", (3, 26), None).await;
}

/// A jamb stops the load: a plywood sheet 1.22 m wide is walked at the hall's 0.9 m side door. The crew stops with the
/// sheet held, the walk says what the load met, nothing is set down, and no part of the sheet is ever in the wall.
/// Main holds it so already (`souls:carry-blocked`): a door that lets a crew through must go on doing so.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_sheet_wider_than_the_side_door_is_held_at_its_jambs_and_named() {
    let (file, at, along) = thing("door-sheet");
    let mut s = site("i8784dj", (22, 69), "door-sheet").await;
    let dir = s.dir.clone();
    let (ground, floor, load) = (s.ground, s.floor, s.load);
    let [back, front] = ends_at(file, at, along);
    let half = 1_829_000 / 2;
    let carry = gather(
        &mut s.a,
        &mut s.b,
        &dir,
        ground,
        [(ground, back), (ground, front)],
    )
    .await
    .expect("offered on the open ground");
    s.a.act("carry:lift", carry, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted on the open ground");
    // 3 m inside the east wall, on the side door's line.
    let walked =
        s.a.act_told_at("eden:walk", floor, point(Vec3::new(12 * M, 0, 10 * M)))
            .await;
    println!(
        "the walk at the side door: {walked:?}; set down: {:?}",
        broke(&dir)
    );
    let Err((name, words, _)) = walked else {
        panic!("a sheet wider than the door is never walked through it");
    };
    assert_eq!(name, "souls:carry-blocked");
    assert!(
        words.contains("the load met"),
        "it names what stops the load: {words}"
    );
    assert!(
        words.len() <= 240 && words.contains("next: "),
        "bounded, with a next step: {words}"
    );
    assert!(
        broke(&dir).is_empty(),
        "nothing set down: {:?}",
        broke(&dir)
    );
    // No part of the sheet in the wall: its middle stays half its length outside the wall's outer face.
    let said = samples(&dir, carry);
    assert!(!said.is_empty(), "the crew's node was moved");
    for p in &said {
        assert!(
            p.position.x >= EAST_FACE + half - 150_000,
            "the sheet in the east wall: {:?}",
            p.position
        );
    }
    assert_eq!(
        stands(&dir)[&body_of(&dir, s.b.id)].0,
        ground,
        "the back never left the open ground"
    );
    both_leave(&mut s, carry).await;
    let rest = put_down(&s, 2);
    println!("rests: {rest:?}");
    drop(s);
    assert_eq!(rest.frame.node, ground, "set down on the open ground");
    assert!(
        rest.position.y.abs() < 200_000 && rest.position.x >= EAST_FACE + half - 150_000,
        "down outside the wall: {:?}",
        rest.position
    );
}

/// The beam lifted on the door's line and its front sent 10 m into the hall, the walk not waited for: the carry.
async fn sent_in(s: &mut Site) -> Id {
    let (file, at, along) = thing("door-beam");
    let dir = s.dir.clone();
    let (ground, floor, load) = (s.ground, s.floor, s.load);
    let [back, front] = ends_at(file, at, along);
    let carry = gather(
        &mut s.a,
        &mut s.b,
        &dir,
        ground,
        [(ground, back), (ground, front)],
    )
    .await
    .expect("offered on the open ground");
    s.a.act("carry:lift", carry, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted on the open ground");
    s.a.send("eden:walk", floor, point(Vec3::new(0, 0, -10 * M)))
        .await;
    carry
}

/// A restart with the front through the door and the back not, going in: the beam is down on the floor under it, in
/// the door's opening, its members are free, and it is taken up again and carried on.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_restart_with_the_crew_split_by_the_door_going_in() {
    let mut s = site("i8784dr", (3, 30), "door-beam").await;
    let carry = sent_in(&mut s).await;
    let at = split(&s, s.a.id, s.b.id, s.floor, s.ground);
    println!("split going in: {at:?}");
    let mut s = restarted(s).await;
    let rest = put_down(&s, 2);
    println!("after the restart: {rest:?}");
    supported(&s, &rest);
    both_leave(&mut s, carry).await;
    taken_on_in(&mut s, &rest).await;
}

/// A restart with the whole crew inside, the carry handed over to the hall's floor: the beam is set down on the hall's
/// floor, under it, not on the open ground its lift began on.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_restart_with_the_crew_inside_sets_the_load_down_on_the_halls_floor() {
    let mut s = site("i8784ds", (3, 30), "door-beam").await;
    let carry = sent_in(&mut s).await;
    let walked = s.a.answer().await;
    println!("the walk in: {walked:?}");
    walked.expect("the crew walks its load in through the door");
    tokio::time::sleep(Duration::from_secs(1)).await;
    let mut s = restarted(s).await;
    let rest = put_down(&s, 2);
    println!("after the restart: {rest:?}");
    assert_eq!(rest.frame.node, s.floor, "down on the hall's floor");
    assert!(
        rest.position.y.abs() < 200_000
            && rest.position.x.abs() < 600_000
            && rest.position.z < -8 * M
            && rest.position.z > -13 * M,
        "under where it was held, 10 m inside: {:?}",
        rest.position
    );
    both_leave(&mut s, carry).await;
    taken_on_in(&mut s, &rest).await;
}

/// A restart with the front out through the door and the back still inside, going out.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_a_restart_with_the_crew_split_by_the_door_going_out() {
    let mut s = site("i8784dt", (3, 30), "door-beam").await;
    let dir = s.dir.clone();
    let (ground, floor, load) = (s.ground, s.floor, s.load);
    let carry = sent_in(&mut s).await;
    let walked = s.a.answer().await;
    println!("the walk in: {walked:?}");
    walked.expect("the crew walks its load in through the door");
    s.b.act("carry:set-down", carry, BTreeMap::new())
        .await
        .expect("set down in the hall");
    both_leave(&mut s, carry).await;
    let rest = put_down(&s, 2);
    let here = Vec3::new(rest.position.x, 0, rest.position.z);
    let [south, north] = ends_at(BEAM, here, [0, 1]);
    let again = gather(
        &mut s.b,
        &mut s.a,
        &dir,
        floor,
        [(floor, north), (floor, south)],
    )
    .await
    .expect("offered at the hall's floor");
    s.b.act("carry:lift", again, BTreeMap::from([(1, load.to_value())]))
        .await
        .expect("lifted on the hall's floor");
    s.b.send("eden:walk", ground, point(Vec3::new(0, 0, 34 * M)))
        .await;
    let at = split(&s, s.b.id, s.a.id, ground, floor);
    println!("split going out: {at:?}");
    let mut s = restarted(s).await;
    let rest = put_down(&s, 4);
    println!("after the restart: {rest:?}");
    supported(&s, &rest);
    both_leave(&mut s, again).await;
    taken_on_in(&mut s, &rest).await;
}

/// A leave in the middle: the back asks to leave with the front through the door. It is accepted, the beam comes down
/// where it is, on the floor under it, the front leaves too, and the beam is taken up again and carried on.
#[tokio::test(flavor = "multi_thread")]
async fn i8784_the_back_leaves_with_the_front_through_the_door_and_the_load_comes_down_there() {
    let mut s = site("i8784dl", (3, 30), "door-beam").await;
    let carry = sent_in(&mut s).await;
    let at = split(&s, s.a.id, s.b.id, s.floor, s.ground);
    println!("split going in: {at:?}");
    s.b.send("activity:leave", carry, BTreeMap::new()).await;
    let left = tokio::time::timeout(Duration::from_secs(20), s.b.answer()).await;
    println!("the back's leave: {left:?}; set down: {:?}", broke(&s.dir));
    left.expect("the back's leave is answered within 20 s")
        .expect("a leave in the middle is accepted");
    let rest = put_down(&s, 2);
    println!("down at the door: {rest:?}");
    supported(&s, &rest);
    s.a.send("activity:leave", carry, BTreeMap::new()).await;
    let left = tokio::time::timeout(Duration::from_secs(20), s.a.answer()).await;
    println!("the front's leave: {left:?}");
    left.expect("the front's leave is answered within 20 s")
        .expect("the front leaves too");
    taken_on_in(&mut s, &rest).await;
}
