//! #12085: whoever is sent into a room gets in where a body can stand in it at all. The library's shed (2.56 m by
//! 2.16 m) with a workbench, a stool, a crate and a toolbox in it has one strip of free floor clear of its doorway,
//! narrower than its places lie apart; a walk to the room was refused `spot-none-near`, though a walk to a point of
//! that strip got in. With one thing more on the strip, what is left is the step just inside the doorway.
//! `cargo test -p worldd --test acts i12085 -- --nocapture`.

use super::*;
use worldd::bodies::{Ask, Asked};

const TICK: i64 = 50_000;
/// How long a walk of 6 m into it may take, µs.
const LONG: i64 = 40_000_000;
/// The room's half sizes, mm.
const HALF: [i64; 2] = [1_280, 1_080];
/// Workbench, stool, crate and toolbox: the middle and the half sizes of each, and how high it is, mm.
const FURNITURE: [[i64; 5]; 4] = [
    [0, -642, 885, 397, 920],
    [-1_060, 860, 180, 180, 675],
    [1_005, 755, 235, 285, 570],
    [1_130, 79, 110, 250, 362],
];

/// One thing more, on the last floor clear of the doorway.
const MORE: [i64; 5] = [-830, 100, 300, 250, 500];

/// The shed alone on an open square, with `furniture` on its floor.
fn shed(furniture: &[[i64; 5]]) -> (Town, BTreeMap<String, Id>) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/kinds/places/shed.json"
    );
    let entry = parse(&std::fs::read_to_string(path).expect("the shed's entry")).expect("its JSON");
    let plan = entry.get("building").expect("its plan");
    let part = |k: &str| plan.get(k).expect("a part of the plan").to_json();
    let walls = part("solids");
    let walls = walls.trim().strip_suffix(']').expect("a list").to_owned();
    let boxes = furniture
        .iter()
        .map(|[x, z, hx, hz, high]| format!(",[{x},{z},{hx},{hz},0,100,{},4,0]", 100 + high));
    let solids = walls + &boxes.collect::<String>() + "]";
    let kind = |r: &str, name: &str, form: &str| {
        let hash = "ab".repeat(32);
        format!(r#"{{"ref":"{r}","hash":"{hash}","name":"{name}","form":"{form}"}}"#)
    };
    let square = "[[-20000,-20000],[20000,-20000],[20000,20000],[-20000,20000]]";
    town_from(&format!(
        r#"{{"format":"souls/import-eden/1","world":"small-room","kinds":[{},{}],"things":[
            {{"id":"square","def":"small-room-square@1","ref":"small-room-square@1","parent":null,"pose":[0,0,0,0],
              "scale_ppm":1000000,"shape":{{"area":{square}}}}},
            {{"id":"shed","def":"small-room-shed@1","ref":"small-room-shed@1","parent":null,"pose":[0,0,0,0],
              "scale_ppm":1000000,"name":"the shed","solids":{solids},"floors":{},"rooms":{},"openings":{}}}],
            "doors":[],"places":[{{"id":"square.area","of":"area","kind":"square","name":"the square",
              "polygon":{square}}}],"bake":{{}},"byRef":{{}}}}"#,
        kind("small-room-square@1", "test:square", "area"),
        kind("small-room-shed@1", "test:shed", "point"),
        part("floors"),
        part("rooms"),
        part("openings"),
    ))
}

/// How a walk to the room ended, whether the body then stands on the shed's floor, whether in the doorway's clearance, and
/// where, mm.
#[derive(Debug)]
struct Ended {
    how: Result<(), String>,
    inside: bool,
    by_the_door: bool,
    at: [i64; 2],
}

/// Walks to the room of the shed with `furniture` from before its door.
fn enter(furniture: &[[i64; 5]]) -> Ended {
    let (town, nodes) = shed(furniture);
    let (ground, room, floor) = (nodes["ground"], nodes["shed/shed"], nodes["shed/floor-0"]);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let start = Vec3::new(0, 0, 6_000_000);
    let placed = town.surfaces[&ground]
        .place(id(100), frame, start, Quat::IDENTITY)
        .expect("it stands");
    let buildings = town.buildings.clone();
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    b.add_body(humanoid(), placed).expect("a body");
    let begun = b.start(vec![(
        id(1),
        Asked {
            body: id(100),
            actor: Actor::Soul(id(100)),
            ask: Ask::Walk {
                node: room,
                point: None,
                gait: None,
            },
            fallbacks: Vec::new(),
        },
    )]);
    let from = b.runner.now;
    let how = match begun.into_iter().find(|(i, _)| *i == id(1)) {
        Some((_, Err(r))) => Err(r.name.to_owned()),
        _ => loop {
            let ended = b.step(b.runner.now + TICK);
            b.start(Vec::new());
            if let Some((_, how)) = ended.into_iter().find(|(i, _)| *i == id(1)) {
                break how;
            }
            assert!(b.runner.now - from < LONG, "the walk ends");
        },
    };
    let pose = b.runner.controller.body(id(100)).expect("it is there").pose;
    let (node, p) = (pose.frame.node, pose.position);
    let ended = Ended {
        how,
        inside: node == floor,
        by_the_door: sim::walk::town::in_passage(&buildings, &[], ground, node, p),
        at: [p.x / 1000, p.z / 1000],
    };
    let took = (b.runner.now - from) / 1000;
    println!(
        "#12085 | {} things: {ended:?} after {took} ms",
        furniture.len()
    );
    ended
}

fn in_room([x, z]: [i64; 2]) -> bool {
    x.abs() < HALF[0] && z.abs() < HALF[1]
}

#[test]
fn i12085_a_small_room_full_of_furniture_is_walked_into() {
    // With the stool, and without it.
    let bare: Vec<_> = (FURNITURE.iter().copied())
        .filter(|f| f[..2] != [-1_060, 860])
        .collect();
    for furniture in [&FURNITURE[..], &bare] {
        let e = enter(furniture);
        assert_eq!(e.how, Ok(()), "{e:?}");
        assert!(e.inside && in_room(e.at) && !e.by_the_door, "{e:?}");
    }
}

#[test]
fn i12085_a_room_with_floor_only_by_its_doorway_is_walked_into() {
    let mut full = FURNITURE.to_vec();
    full.push(MORE);
    let e = enter(&full);
    assert_eq!(e.how, Ok(()), "{e:?}");
    assert!(e.inside && in_room(e.at) && e.by_the_door, "{e:?}");
}

/// With nothing in it one stands at its middle, as before.
#[test]
fn i12085_an_empty_room_is_stood_in_at_its_middle() {
    let e = enter(&[]);
    assert_eq!(e.how, Ok(()), "{e:?}");
    let off = e.at[0].abs().max(e.at[1].abs());
    assert!(e.inside && off <= 100, "{e:?}");
}
