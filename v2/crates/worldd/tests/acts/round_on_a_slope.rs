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

/// #11884: where somebody lies on the ground, rising (`FLAT` false) or level, and the walker `BY` mm along them from their
/// middle, 2.5 m to the one side (`BACK`: to the other).
fn one_lies<const FLAT: bool, const BY: i64, const BACK: bool>()
-> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = hillside();
    let x = if FLAT { 20 * M } else { BLOCK[0] - 9 * M };
    let by = on_slope_from([x, BLOCK[1] - 8 * M]);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let place = |who, at| town.surfaces[&ground].place(who, frame, at, Quat::IDENTITY);
    let two = place(w2(), by)?;
    let ahead = two.pose.orientation.rotate(Vec3::new(M, 0, 0)).unwrap();
    let away = if BACK { -5 * M / 2 } else { 5 * M / 2 };
    let from = on_slope_from([
        by.x + ahead.x / 1000 * BY - ahead.z / 1000 * (away / 1000),
        by.z + ahead.z / 1000 * BY + ahead.x / 1000 * (away / 1000),
    ]);
    let one = place(w1(), from)?;
    let mut b = Bodies::new(town, 50_000)?;
    b.add_body(humanoid(), one)?;
    b.add_body(humanoid(), two)?;
    super::lying_room::lies_on_the_ground(&mut b, w2());
    Ok(b)
}

/// [`on_slope`], and level west of [`FOOT`].
fn on_slope_from([x, z]: [i64; 2]) -> Vec3 {
    Vec3::new(x, on_slope([x, z]).y.max(0), z)
}

/// Who walks across somebody who lies goes round the head or the feet on ground that rises as on level ground, wherever
/// along them the walk's line leads, and also where it leads to a corner first: at the edge of a square of the ground on a
/// long straight way, or at a block. A walker keeps off their middle and both ends, so one that comes slantwise dips a
/// little nearer to the line between two of them.
#[test]
fn i11884_somebody_who_lies_on_a_slope_is_walked_round_as_on_level_ground() {
    type Make = fn() -> Result<Bodies, replica::effects::Refusal>;
    let scenes: [(&str, Make); 17] = [
        ("level, middle", one_lies::<true, 0, false>),
        ("level, legs", one_lies::<true, 285, true>),
        ("rising, head", one_lies::<false, -500, false>),
        ("rising, head, back", one_lies::<false, -500, true>),
        ("rising, chest", one_lies::<false, -285, false>),
        ("rising, chest, back", one_lies::<false, -285, true>),
        ("rising, middle", one_lies::<false, 0, false>),
        ("rising, middle, back", one_lies::<false, 0, true>),
        ("rising, legs", one_lies::<false, 285, false>),
        ("rising, legs, back", one_lies::<false, 285, true>),
        ("rising, feet", one_lies::<false, 500, false>),
        ("rising, feet, back", one_lies::<false, 500, true>),
        ("far, level, middle", one_lies::<true, 0, true>),
        ("far, rising, middle", one_lies::<false, 0, true>),
        ("far, rising, legs", one_lies::<false, 285, true>),
        ("far, rising, chest", one_lies::<false, -285, true>),
        ("corner, rising, middle", one_lies::<false, -1430, true>),
    ];
    let mut over = Vec::new();
    for (name, make) in scenes {
        let b = make().unwrap();
        let c = &b.runner.controller;
        let [a, z] = sim::host::down_at(c, c.body(w2()).unwrap()).expect("one lies there");
        let from = c.body(w1()).unwrap().pose.position;
        let [near, far] = [a, z].map(|p| [p.x - from.x, p.z - from.z]);
        // The other side of them: across the line they take.
        let u = [far[0] - near[0], far[1] - near[1]];
        let l = i64::try_from((i128::from(u[0]).pow(2) + i128::from(u[1]).pow(2)).isqrt()).unwrap();
        let n = [
            -u[1] / 1000 * 1000 / (l / 1000),
            u[0] / 1000 * 1000 / (l / 1000),
        ];
        let off = (near[0] / 1000 * n[0] + near[1] / 1000 * n[1]) / 1000;
        let to = on_slope_from([from.x + 2 * off * n[0], from.z + 2 * off * n[1]]);
        let to = match name.split(',').next() {
            Some("far") => on_slope_from([to.x, to.z + 6 * M]),
            Some("corner") => on_slope_from([BLOCK[0], BLOCK[1] + HALF + 3 * M]),
            _ => to,
        };
        let run = lockstep_with(make);
        let (answer, rungs) = walk_in(&run, to, 400);
        // How near it came to their line, and to its middle and either end, mm.
        let (mut least, mut end) = (i64::MAX, i64::MAX);
        let middle = Vec3::new((a.x + z.x) / 2, a.y, (a.z + z.z) / 2);
        let log = run.store.0.lock().unwrap().bytes.clone();
        for rec in recover(&log).unwrap().records {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if b == w1() {
                        least = least.min(sim::spots::to_segment(pose.position, a, z) / 1000);
                        for at in [a, middle, z] {
                            end = end.min(sim::spots::flat(pose.position, at) / 1000);
                        }
                    }
                }
            }
        }
        println!(
            "#11884 {name}: {answer:?}, rungs {:?}, nearest {end} mm to a point, {least} mm to the line {a:?} {z:?}, from {from:?} to {to:?}",
            names(&rungs)
        );
        // The one slantwise by a block's corner comes nearer: 258 and 219 mm measured (#11992).
        let (from_points, from_line) = match name {
            "corner, rising, middle" => (250, 210),
            _ => (300, 300),
        };
        let near = end < from_points || least < from_line;
        if !matches!(answer, (1, Ok(_))) || !rungs.is_empty() || near {
            over.push((name, answer, end, least));
        }
        run.world.stop();
    }
    assert!(over.is_empty(), "went over them: {over:?}");
}
