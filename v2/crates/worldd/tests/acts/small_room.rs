//! #12085: whoever is sent into a room gets in where a body can stand in it at all. The library's shed (2.56 m by
//! 2.16 m) with a workbench, a stool, a crate and a toolbox in it has floor to stand on only within a step of its
//! doorway, where nobody is stopped as long as there is another place; a walk to the room was refused
//! `spot-none-near`, though a walk to a point of that floor got in.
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

/// Walks to the room of the shed with `furniture`, one after the other from before its door: how each walk ended, and
/// the floor each then stands on and where on it, mm.
fn enter(furniture: &[[i64; 5]], many: u64) -> Vec<(Result<(), String>, bool, [i64; 2])> {
    let (town, nodes) = shed(furniture);
    let (ground, room, floor) = (nodes["ground"], nodes["shed/shed"], nodes["shed/floor-0"]);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let placed: Vec<_> = (0..many)
        .map(|k| {
            let at = Vec3::new(k as i64 * 1_500_000, 0, 6_000_000);
            town.surfaces[&ground]
                .place(id(100 + k), frame, at, Quat::IDENTITY)
                .expect("it stands")
        })
        .collect();
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    for p in placed {
        b.add_body(humanoid(), p).expect("a body");
    }
    let mut out = Vec::new();
    for k in 0..many {
        let (walk, who) = (id(1 + k), id(100 + k));
        let begun = b.start(vec![(
            walk,
            Asked {
                body: who,
                actor: Actor::Soul(who),
                ask: Ask::Walk {
                    node: room,
                    point: None,
                    gait: None,
                },
                fallbacks: Vec::new(),
            },
        )]);
        let from = b.runner.now;
        let how = match begun.into_iter().find(|(i, _)| *i == walk) {
            Some((_, Err(r))) => Err(r.name.to_owned()),
            _ => loop {
                let ended = b.step(b.runner.now + TICK);
                b.start(Vec::new());
                if let Some((_, how)) = ended.into_iter().find(|(i, _)| *i == walk) {
                    break how;
                }
                assert!(b.runner.now - from < LONG, "the walk ends");
            },
        };
        let pose = b.runner.controller.body(who).expect("it is there").pose;
        let at = [pose.position.x / 1000, pose.position.z / 1000];
        println!(
            "#12085 | {} things, Soul {k}: {how:?} after {} ms, in {}, at {at:?} mm",
            furniture.len(),
            (b.runner.now - from) / 1000,
            pose.frame.node == floor
        );
        out.push((how, pose.frame.node == floor, at));
    }
    out
}

fn in_room([x, z]: [i64; 2]) -> bool {
    x.abs() < HALF[0] && z.abs() < HALF[1]
}

#[test]
fn i12085_a_room_with_floor_only_by_its_doorway_is_walked_into() {
    // With the stool, and without it.
    let bare: Vec<_> = (FURNITURE.iter().copied())
        .filter(|f| f[..2] != [-1_060, 860])
        .collect();
    for furniture in [&FURNITURE[..], &bare] {
        let (how, inside, at) = enter(furniture, 1).remove(0);
        assert_eq!(how, Ok(()), "{at:?}");
        assert!(inside && in_room(at), "in the shed: {at:?}");
    }
}

/// With nothing in it one stands at its middle, as before.
#[test]
fn i12085_a_room_with_a_place_clear_of_its_doorway_keeps_it_clear() {
    let (how, inside, at) = enter(&[], 1).remove(0);
    assert_eq!(how, Ok(()), "{at:?}");
    let off = at[0].abs().max(at[1].abs());
    assert!(inside && off <= 100, "at its middle: {at:?}");
}
