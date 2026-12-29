//! What the walk tests share (T9c #3127): N2's test world as a town, a humanoid body, and a walker run through the
//! host: its legs planned by the town, N7's walk (`skills::route`) as its skill.

#![allow(dead_code)]

pub mod trace;
pub mod yard;

use import_eden::Import;
use replica::bodies::{Class, Family, Resource};
use replica::effects::{Header, Refusal, schema_hash};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::time::Micros;
use sim::host::Runner;
use sim::links::Doors;
use sim::mover::Body;
use sim::walk::town::Town;
use sim::walk::{Leg, World};
use skills::route::Route;
use std::collections::BTreeMap;

pub fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

/// The test world as a town, with a door writer whose header names `fixture`, and its named nodes.
pub fn town(fixture: &[u8]) -> (Town, BTreeMap<String, Id>) {
    let w = testworld::generate(1, 0).expect("the test world");
    town_of(
        import_eden::load(&w.text).expect("the test world loads"),
        fixture,
    )
}

/// A level piece of a deck, mm: its height, from which x to which, from which z to which.
pub type Piece = (i64, i64, i64, i64, i64);

/// The open ground with a deck of `pieces` on it, its path along x from `from` to `to`, `wide` across, mm.
pub fn land(pieces: &[Piece], (from, to): (i64, i64), wide: i64) -> String {
    let floors: Vec<String> = pieces
        .iter()
        .map(|(y, a, b, c, d)| {
            format!(
                r#"{{"level": 0, "y": {y}, "polygon": [[{a}, {d}], [{b}, {d}], [{b}, {c}], [{a}, {c}]], "tag": "deck", "abs": true}}"#
            )
        })
        .collect();
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "path", "layer": "surface", "door": false, "mesh": false, "slots": 0}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck", "worldShape": true,
     "shape": {"path": [[FROM, 0], [TO, 0]], "width": WIDE}, "floors": [PIECES]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": COUNT, "solids": 0, "slots": 0, "windows": 0, "doorways": 0},
  "byRef": {"core-deck@1": 1}
}"#
    .replace("FROM", &from.to_string())
    .replace("TO", &to.to_string())
    .replace("WIDE", &wide.to_string())
    .replace("PIECES", &floors.join(", "))
    .replace("COUNT", &floors.len().to_string())
}

/// A hall 6 m square on the flat open ground, walls round it, with no other ways in and out than `doors`: open doorways in
/// its south wall, at z = 3 m to 3.1 m, each with where its middle is along x and how wide it is, mm, from west to east.
pub fn hall(doors: &[(i64, i64)]) -> String {
    let (mut wall, mut openings, mut from) = (Vec::new(), Vec::new(), -3_000);
    for (k, &(x, wide)) in doors.iter().enumerate() {
        wall.push((from, x - wide / 2));
        from = x + wide / 2;
        openings.push(format!(
            r#"{{"id": "door-{k}", "kind": "door", "at": [{x}, 3050], "yaw": 0, "width": {wide}, "height": 2100, "sill": 0,
                "level": 0, "from": "hall", "fromWall": true, "state": "always", "inRoom": [0, {x}, 3050, 0]}}"#
        ));
    }
    wall.push((from, 3_000));
    let south: Vec<String> = (wall.iter())
        .map(|(a, b)| {
            format!(
                "[{}, 3050, {}, 50, 0, 0, 2400, 5, 0]",
                (a + b) / 2,
                (b - a) / 2
            )
        })
        .collect();
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-hall@1", "hash": "aa", "name": "core:hall", "form": "point"}],
  "things": [
    {"id": "e_hall", "def": "core-hall@1", "ref": "core-hall@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-hall",
     "floors": [{"level": 0, "y": 0, "polygon": [[-3000, -3000], [3000, -3000], [3000, 3000], [-3000, 3000]]}],
     "rooms": [{"id": "hall", "name": "Hall", "floor": 0, "pose": [0, 0, 0, 0], "height": 2400,
                "polygon": [[-3000, -3000], [3000, -3000], [3000, 3000], [-3000, 3000]]}],
     "openings": [OPENINGS],
     "solids": [SOUTH,
                [-3050, 0, 50, 3100, 0, 0, 2400, 5, 0], [3050, 0, 50, 3100, 0, 0, 2400, 5, 0],
                [0, -3050, 3000, 50, 0, 0, 2400, 5, 0]]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 1, "floors": 1, "floor surfaces": 1, "solids": SOLIDS, "slots": 0, "windows": 0, "doorways": DOORWAYS},
  "byRef": {"core-hall@1": 1}
}"#
    .replace("OPENINGS", &openings.join(", "))
    .replace("SOUTH", &south.join(", "))
    .replace("SOLIDS", &(south.len() + 3).to_string())
    .replace("DOORWAYS", &doors.len().to_string())
}

/// A loaded world as a town, with a door writer whose header names `fixture`, and its named nodes.
pub fn town_of(im: Import, fixture: &[u8]) -> (Town, BTreeMap<String, Id>) {
    town_read(im, fixture, None)
}

/// As [`town_of`], each building read with the room check (#8412) or by its crossings' ends alone, whatever the
/// engine reads by default (`Town::new_reading`).
pub fn town_reading(im: Import, fixture: &[u8], room: bool) -> (Town, BTreeMap<String, Id>) {
    town_read(im, fixture, Some(room))
}

fn town_read(im: Import, fixture: &[u8], room: Option<bool>) -> (Town, BTreeMap<String, Id>) {
    let Import {
        tree, rules, nodes, ..
    } = im;
    let root = nodes["world"];
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, fixture).to_bytes()),
        ),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(Vec::new())),
        (7, Value::Array(Vec::new())),
    ]));
    let header = Header::read(&encode(&v).unwrap()).unwrap();
    let next = tree.to_state().next;
    let ground = nodes["ground"];
    let doors = Doors::new(header, rules, next);
    let t = match room {
        Some(room) => Town::new_reading(tree, ground, doors, room),
        None => Town::new(tree, ground, doors),
    }
    .expect("the town");
    (t, nodes)
}

pub fn stand(t: &Town, who: Id, node: Id, at: Vec3) -> Body {
    t.surfaces[&node]
        .place(who, Frame { node, slot: None }, at, Quat::IDENTITY)
        .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail))
}

/// A Little Martian that floats: its walk class, its height and how high it hovers.
pub fn floater() -> Build {
    Build {
        size: Size::Medium,
        height_mm: 559,
        hover_mm: 1_191,
        ..Build::STANDARD
    }
}

/// A body of `build`, id 1, on `node`'s surface at `at`, in the town's classes and in the runner `r`.
pub fn placed(r: &mut Runner, t: &mut Town, node: Id, at: Vec3, build: Build) -> Body {
    let (who, frame) = (id(1), Frame { node, slot: None });
    t.prepare_classes([build.size]).unwrap();
    t.set_class(who, build.size);
    let body = t.surfaces_for(build.size).unwrap()[&node]
        .place_built(who, frame, at, Quat::IDENTITY, build)
        .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
    r.controller.add_built(humanoid(), body, build).unwrap();
    body
}

pub fn humanoid() -> Family {
    let r = |n: &str, class| Resource {
        name: Name::new(n).unwrap(),
        class,
        slot: None,
    };
    Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: vec![
            r("souls:leg-left", Class::Locomotion),
            r("souls:leg-right", Class::Locomotion),
        ],
    }
}

/// N7's walk for `legs`, at `speed`.
pub fn route(legs: &[Leg], speed: i64, tick: Micros) -> Box<Route> {
    let legs = legs
        .iter()
        .map(|l| skills::route::Leg {
            to: l.to,
            link: l.link,
        })
        .collect();
    Box::new(Route::new(legs, speed, tick))
}

/// A walker: `body` (new to the runner, or already in it) walks at `speed` to `goal` on `node`, its legs planned by
/// the town. Returns the legs.
pub fn walk(
    r: &mut Runner,
    t: &mut Town,
    body: Body,
    speed: i64,
    node: Id,
    goal: Vec3,
) -> Result<Vec<Leg>, Refusal> {
    let legs = t.plan(&body, node, goal)?;
    let skill = route(&legs, speed, r.tick);
    if r.controller.body(body.id).is_some() {
        r.start(body.id, skill)?;
    } else {
        r.add(humanoid(), body, skill)?;
    }
    Ok(legs)
}

/// `body`, of `size`, walked from where it stands to `goal` on `node` as a world walks it, with the stages a stuck walker
/// goes through (`sim::unstick`), in a runner of its own: the ticks it took and its place at each, by the node it stood on.
/// An error where it has no way, is refused on it, or ends elsewhere.
pub fn walked(
    t: &mut Town,
    body: Body,
    size: Size,
    node: Id,
    goal: Vec3,
) -> Result<(u32, Vec<(Id, Vec3)>), String> {
    const SPEED: i64 = 1_400_000;
    let said = |e: Refusal| format!("{}: {}", e.name, e.detail);
    let build = Build {
        size,
        ..Build::STANDARD
    };
    let me = body.id;
    t.set_class(me, size);
    let legs = t.plan(&body, node, goal).map_err(said)?;
    let mut c = Runner::new(50_000);
    c.controller
        .add_built(humanoid(), body, build)
        .map_err(said)?;
    c.start(me, route(&legs, SPEED, c.tick)).map_err(said)?;
    let mut ladder = sim::unstick::Ladder::new();
    ladder.add(me, me, SPEED, node, goal, legs);
    let (mut line, mut ticks) = (Vec::new(), 0);
    while !ladder.done(&c) {
        ticks += 1;
        if ticks > 2_000 {
            return Err("it does not come to an end".into());
        }
        ladder.step(&mut c, t).map_err(said)?;
        let p = c.controller.body(me).ok_or("it is gone")?.pose;
        line.push((p.frame.node, p.position));
    }
    let end = c.controller.body(me).ok_or("it is gone")?.pose;
    let off = dist(
        Vec3::new(goal.x, 0, goal.z),
        Vec3::new(end.position.x, 0, end.position.z),
    );
    if end.frame.node != node || off > skills::route::AT_GOAL {
        return Err(format!(
            "it ends elsewhere, {} mm off: {end:?}",
            off / 1_000
        ));
    }
    Ok((ticks, line))
}

/// A walker sent to a point (N9): `body` (new to the runner, or already in it) asks a standing spot near `target`
/// for the order `order`, and walks there at `speed` once one is granted.
pub fn send(
    r: &mut Runner,
    body: Body,
    speed: i64,
    target: sim::spots::Target,
    order: Id,
) -> Result<(), Refusal> {
    let who = body.id;
    if r.controller.body(who).is_none() {
        r.add_body(humanoid(), body)?;
    }
    r.send(who, Box::new(Route::sent(speed, r.tick)), target, order)
}

/// The straight distance between two points, µm (rounded down).
pub fn dist(a: Vec3, b: Vec3) -> i64 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    (d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)).isqrt() as i64
}

/// When `who`'s walk arrived (the tick's start), if it did.
pub fn arrived(r: &Runner, who: Id) -> Option<Micros> {
    match r.ended.get(&who) {
        Some((at, replica::host::Progress::Done)) => Some(*at),
        _ => None,
    }
}
