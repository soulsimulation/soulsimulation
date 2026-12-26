//! #9252: who may walk over a piece of ground may walk round somebody who stands on it. In a served world, whose ways
//! are looked for off its clock, on ground that rises 10 mm a metre: a walker sent past somebody who stays by their
//! order, in the open and off the corner of a block, is past them without the world's ladder, both ways. Before, a
//! point beside them that lay higher or lower than the walker counted as shut, and it stood there until the ladder's
//! shoulder turn. `cargo test -p worldd --test acts round_on_a_slope -- --nocapture`.
use super::*;

const M: i64 = 1_000_000;
/// The ground rises eastward from here, this many µm a metre.
const FOOT: i64 = 64 * M;
const RISE: i64 = 10_000;
/// The block's middle, and half its side.
const BLOCK: [i64; 2] = [110 * M, 20 * M];
const HALF: i64 = 2_500_000;

fn on_slope([x, z]: [i64; 2]) -> Vec3 {
    Vec3::new(x, (x - FOOT) / M * RISE, z)
}

/// The test world's town with terrain, flat west of [`FOOT`] and rising east of it, and the block on the slope.
fn hillside() -> (Town, Id) {
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let p = on_slope(BLOCK);
    let at = format!("[{}, {}, {}, 0]", p.x / 1000, p.y / 1000, p.z / 1000);
    let half = HALF / 1000;
    let kind = format!(
        r#"{{"ref": "core-wall@1", "hash": "{}", "name": "core:wall", "form": "point", "layer": "solid",
            "door": false, "mesh": false, "slots": 0}}"#,
        "ab".repeat(32)
    );
    let thing = format!(
        r#"{{"id": "block", "def": "core-wall@1", "ref": "core-wall@1", "parent": null, "pose": {at}, "world": {at},
            "scale_ppm": 1000000, "name": "block",
            "solids": [[0, 0, {half}, {half}, 0, -1500, 2400, 1, 0]]}}"#
    );
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(parse(&kind).unwrap()),
            ("things", Json::Arr(a)) => a.push(parse(&thing).unwrap()),
            _ => {}
        }
    }
    // Tiles 64 m a side, one cell each: four heights (little-endian i32 mm) in base64, 0 all over, or 0 at the tile's
    // west side and 640 mm at its east.
    let tiles: Vec<String> = (-2..=1)
        .flat_map(|x| (-2..=1).map(move |z| (x, z)))
        .map(|(x, z)| {
            let heights = if x == 1 {
                "AAAAAIACAAAAAAAAgAIAAA=="
            } else {
                "AAAAAAAAAAAAAAAAAAAAAA=="
            };
            format!(r#"{{"tx": {x}, "tz": {z}, "heights": "{heights}", "classes": "AA=="}}"#)
        })
        .collect();
    let tiles = format!(r#"{{"tileM": 64, "tiles": [{}]}}"#, tiles.join(","));
    top.push(("ground".into(), parse(&tiles).unwrap()));
    let (town, nodes) = town_from(&facts.to_json());
    assert_eq!(nodes["ground"], ground());
    (town, nodes["ground"])
}

/// Where the walker starts, where it goes, and where the other stays: past the block's corner, or in the open.
const fn scene(corner: bool, back: bool) -> [[i64; 2]; 3] {
    let [x, z] = [BLOCK[0] - HALF, BLOCK[1] - HALF];
    let (a, b, by) = if corner {
        (
            [x + 3 * M, z - 2 * M],
            [x - 2 * M, z + 3 * M],
            [x - 390_000, z - 390_000],
        )
    } else {
        ([x - 9 * M, z], [x - 3 * M, z], [x - 6 * M, z])
    };
    if back { [b, a, by] } else { [a, b, by] }
}

fn one_stays<const CORNER: bool, const BACK: bool>() -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = hillside();
    let [from, _, by] = scene(CORNER, BACK).map(on_slope);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let place = |who, at| town.surfaces[&ground].place(who, frame, at, Quat::IDENTITY);
    let (one, two) = (place(w1(), from)?, place(w2(), by)?);
    let mut b = Bodies::new(town, 50_000)?;
    b.add_body(humanoid(), one)?;
    b.add_body(humanoid(), two)?;
    b.runner.staying.insert(w2());
    Ok(b)
}

#[test]
fn i9252_somebody_who_stays_on_a_slope_is_walked_round_in_a_served_world() {
    type Make = fn() -> Result<Bodies, replica::effects::Refusal>;
    let scenes: [(bool, bool, Make); 4] = [
        (false, false, one_stays::<false, false>),
        (false, true, one_stays::<false, true>),
        (true, false, one_stays::<true, false>),
        (true, true, one_stays::<true, true>),
    ];
    let mut wrong = Vec::new();
    for (corner, back, make) in scenes {
        let run = lockstep_with(make);
        let [_, to, by] = scene(corner, back).map(on_slope);
        let (answer, rungs) = walk_in(&run, to, 400);
        let r = run.replay();
        let (p, stayed) = (at(&r, w1()), at(&r, w2()));
        println!(
            "#9252 corner {corner}, back {back}: {answer:?}, rungs {:?}, at {p:?} for {to:?}, the other at {stayed:?}",
            names(&rungs)
        );
        if !matches!(answer, (1, Ok(_)))
            || !rungs.is_empty()
            || [stayed.x, stayed.z] != [by.x, by.z]
        {
            wrong.push((corner, back, answer));
        }
        run.world.stop();
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
