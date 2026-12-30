//! #12145: who sits facing whom hears them. Four benches stand about a fire as Eden's do, 6 and 7 m from the one across,
//! and ordinary talk carries 5 m: a line said on one never reached the bench across the fire. The world's own bodies on
//! their benches, and once the whole way, from a Soul's say to what each of the others is sent.
use super::seated_hearing::Served;
use super::*;
use replica::moves::Place;
use sim::controller::Stance;
use sim::slots::PlaceAt;
use worldd::bodies::Placed;

/// One box of a thing: its middle, half sizes, turn, foot and top, as a thing's record lists them, mm.
type Row = [i64; 7];

/// Eden's bench: its two ends, which are its legs and hold its back; seat and back are too thin to be boxes.
const BENCH: [Row; 6] = [
    [-720, 0, 20, 235, 0, 15, 425],
    [720, 0, 20, 235, 0, 15, 425],
    [-720, -218, 30, 52, 0, 369, 625],
    [-720, -262, 30, 52, 0, 615, 871],
    [720, -218, 30, 52, 0, 369, 625],
    [720, -262, 30, 52, 0, 615, 871],
];
/// Eden's table: its four legs, and nothing between them.
const TABLE: [Row; 4] = [
    [-520, -320, 30, 30, 0, 0, 700],
    [520, -320, 30, 30, 0, 0, 700],
    [-520, 320, 30, 30, 0, 0, 700],
    [520, 320, 30, 30, 0, 0, 700],
];
/// Eden's campfire: its sticks and the three logs laid round it, each with a place on it.
const FIRE: [Row; 9] = [
    [0, 300, 60, 219, 180_023, 23, 272],
    [0, -100, 60, 219, 180_023, 158, 407],
    [259, -151, 60, 219, 300_298, 23, 272],
    [-87, 51, 60, 219, 300_298, 158, 407],
    [-261, -147, 60, 219, 60_619, 23, 272],
    [87, 49, 60, 219, 60_619, 158, 407],
    [1_683, 1_081, 700, 200, 57_296, 0, 400],
    [83, -1_998, 700, 200, 177_617, 0, 400],
    [-1_767, 937, 700, 200, 297_938, 0, 400],
];
/// The middle of the ground the things stand on, µm.
const MIDDLE: Vec3 = Vec3 {
    x: -45_000_000,
    y: 0,
    z: 30_000_000,
};

/// `x` and `z` mm from the middle.
fn off(x: i64, z: i64) -> Vec3 {
    Vec3::new(MIDDLE.x + x * 1000, 0, MIDDLE.z + z * 1000)
}

/// A thing with two places to sit in: where it stands (mm from the middle) and how it is turned (degrees), its boxes,
/// each place's x and own turn (degrees), and who sits there.
struct Seats {
    at: [i64; 2],
    yaw: i64,
    rows: Vec<Row>,
    places: [(i64, i64); 2],
    who: [Option<Id>; 2],
}

/// A bench at `at` facing `yaw`, `who` in its first place and in its second.
fn bench(at: [i64; 2], yaw: i64, who: [Option<Id>; 2]) -> Seats {
    Seats {
        at,
        yaw,
        rows: BENCH.to_vec(),
        places: [(-400, 0), (400, 0)],
        who,
    }
}

/// A thing nobody sits on.
struct Other {
    at: [i64; 2],
    rows: Vec<Row>,
}

/// What stands on the ground, who sits on it, and who stands by (mm from the middle).
#[derive(Default)]
struct Scene {
    seats: Vec<Seats>,
    others: Vec<Other>,
    standing: Vec<(Id, [i64; 2])>,
}

fn turned(yaw: i64) -> Quat {
    Quat::from_yaw_mdeg(yaw * 1000).unwrap()
}

/// The benches' ids, and the other things'.
fn seat(n: usize) -> Id {
    id(300 + n as u64)
}

fn other(n: usize) -> Id {
    id(400 + n as u64)
}

/// The kind all the benches are of: two places, where a sitter's hips are.
fn seats_entry(places: [(i64, i64); 2]) -> Json {
    let [(a, turn_a), (b, turn_b)] = places.map(|(x, turn)| (x, turn * 1000));
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:bar", "owner": "thing",
          "points": {{ "front_1": {{ "role": "stand", "at_mm": [{a}, 0, 640] }},
            "front_2": {{ "role": "stand", "at_mm": [{b}, 0, 640] }} }},
          "slots": {{ "one": {{ "admits": "body", "posture": "sit", "most": 1, "at_mm": [{a}, 450, 0],
              "yaw_mdeg": {turn_a}, "stand": "front_1" }},
            "two": {{ "admits": "body", "posture": "sit", "most": 1, "at_mm": [{b}, 450, 0],
              "yaw_mdeg": {turn_b}, "stand": "front_2" }} }},
          "geometry": {{ "bounds_mm": [1500, 450, 500] }} }}"#
    ))
    .unwrap()
}

impl Scene {
    /// The world as its log last had it.
    fn replica(&self) -> Replica {
        let g = ground();
        let int = |n: i64| {
            u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
        };
        let stands = |thing, kind, at: [i64; 2], yaw, rows: &[Row]| {
            let (on, mut c) = create(thing, kind, g, off(at[0], at[1]));
            if let Change::Create { pose, fields, .. } = &mut c {
                pose.orientation = turned(yaw);
                let rows = rows.iter().map(|r| Value::Array(r.map(int).to_vec()));
                fields.insert(sim::ground::scene::F_SOLIDS, Value::Array(rows.collect()));
            }
            (on, c)
        };
        let (_, mut floor) = create(g, OPEN_GROUND, zone_place(), Vec3::ZERO);
        if let Change::Create { fields, .. } = &mut floor {
            // Flat tiles from 60 m to 30 m west, 20 m to 40 m along z.
            fields.insert(sim::ground::scene::F_TILE_SIZE, Value::Uint(10_000));
            let tiles = [-6_i64, -5, -4]
                .into_iter()
                .flat_map(|x| [2, 3].map(|z| (x, z)))
                .map(|(x, z)| {
                    Value::Array(vec![
                        int(x),
                        int(z),
                        Value::Bytes(vec![0; 16]),
                        Value::Bytes(vec![0]),
                    ])
                })
                .collect();
            fields.insert(sim::ground::scene::F_TILES, Value::Array(tiles));
        }
        let mut changes = vec![(zone_place(), floor)];
        for (n, s) in self.seats.iter().enumerate() {
            changes.push(stands(seat(n), BAR, s.at, s.yaw, &s.rows));
            for (slot, body) in (1..).zip(s.who) {
                let Some(body) = body else { continue };
                let (_, mut sits) = create(body, BODY, seat(n), Vec3::ZERO);
                if let Change::Create { pose, .. } = &mut sits {
                    pose.frame.slot = Some(slot);
                    pose.support = Support::Slot;
                }
                changes.push((seat(n), sits));
            }
        }
        for (n, o) in self.others.iter().enumerate() {
            changes.push(stands(other(n), WALLS, o.at, 0, &o.rows));
        }
        for &(body, [x, z]) in &self.standing {
            changes.push(create(body, BODY, g, off(x, z)));
        }
        world_of(zone_place(), changes)
    }

    /// Its bodies: the sitters as a restart seats them, the rest standing.
    fn bodies(&self) -> Result<Bodies, replica::effects::Refusal> {
        let r = self.replica();
        let g = ground();
        let doors = Doors::new(r.header().clone(), tree_rules(), r.tree().to_state().next);
        let town = Town::new(r.tree().frozen(), g, doors).unwrap();
        let on_ground = Frame {
            node: g,
            slot: None,
        };
        let stand = |body, at: Vec3| {
            town.surfaces[&g]
                .place(body, on_ground, at, Quat::IDENTITY)
                .unwrap()
        };
        let mut standing = Vec::new();
        for &(body, [x, z]) in &self.standing {
            standing.push(stand(body, off(x, z)));
        }
        let (mut placed, mut sat, mut places) = (Placed::new(), Vec::new(), Vec::new());
        for (n, s) in self.seats.iter().enumerate() {
            let facing = turned(s.yaw);
            let from = |p: Vec3| {
                off(s.at[0], s.at[1])
                    .plus(facing.rotate(p).unwrap())
                    .unwrap()
            };
            for ((slot, body), (x, turn)) in (1..).zip(s.who).zip(s.places) {
                let point = Vec3::new(x * 1000, 450_000, 0);
                places.push(PlaceAt {
                    thing: seat(n),
                    place: Place {
                        slot,
                        height: 450_000,
                        stand: [0, 640_000],
                    },
                    point: from(point),
                    facing,
                    floor: g,
                    more: Vec::new(),
                    turns: Vec::new(),
                    yaw: turn * 1000,
                });
                let Some(body) = body else { continue };
                // Behind the seat, where nothing stands: its place takes it from there.
                let behind = from(Vec3::new(x * 1000, 0, -900_000));
                sat.push(stand(body, Vec3::new(behind.x, 0, behind.z)));
                let pose = Pose {
                    frame: Frame {
                        node: seat(n),
                        slot: Some(slot),
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                };
                placed.insert(body, (pose, Some(Stance::Sit)));
            }
        }
        let mut b = Bodies::new(town, 50_000)?;
        for body in standing {
            b.add_body(humanoid(), body)?;
        }
        for body in sat {
            b.add_body_at(humanoid(), body, &placed)?;
        }
        for p in places {
            b.add_place(p)?;
        }
        let refused = b.seat_placed(&placed, &Default::default(), 0);
        assert!(refused.is_empty(), "seated: {refused:?}");
        Ok(b)
    }

    /// Who hears each of `speakers` for sitting facing it.
    fn round<const N: usize>(&self, speakers: [Id; N]) -> [BTreeSet<Id>; N] {
        let b = self.bodies().unwrap();
        speakers.map(|s| b.round(s))
    }
}

/// Those on the south, north, west and east bench.
fn four() -> [Id; 4] {
    [w1(), w2(), id(101), id(102)]
}

/// Eden's fire: a bench 3 m south and north of it, 3.5 m west and east, one Soul on each, facing it.
fn round_the_fire() -> Scene {
    let [south, north, west, east] = four();
    Scene {
        seats: vec![
            bench([0, -3_000], 0, [Some(south), None]),
            bench([0, 3_000], 180, [Some(north), None]),
            bench([-3_500, 0], 90, [Some(west), None]),
            bench([3_500, 0], 270, [Some(east), None]),
        ],
        others: vec![Other {
            at: [0, 0],
            rows: FIRE.to_vec(),
        }],
        standing: Vec::new(),
    }
}

/// The whole way: each of the four hears every line said there. A Soul that stands by the fire is heard, and hears,
/// as far as talk carries; and so is one of the four, once it has got up.
#[test]
fn i12145_four_round_one_fire_hear_every_line() {
    let mut scene = round_the_fire();
    let by = id(103);
    // 1.5 m behind the west bench: 5.0 m or less from nobody but who sits there.
    scene.standing = vec![(by, [-5_000, 400])];
    let mut souls = four().to_vec();
    souls.push(by);
    let entry = seats_entry(scene.seats[0].places);
    let replica = scene.replica();
    let mut s = Served::start_in(replica, move || scene.bodies(), vec![(BAR, entry)], souls);
    let [_, _, west, east] = four();
    for who in four() {
        let mut hear = BTreeSet::from(four());
        if who == west {
            hear.insert(by);
        }
        assert_eq!(s.speak(who, "test:say", None), hear, "a line of {who:?}");
    }
    assert_eq!(
        s.speak(by, "test:say", None),
        BTreeSet::from([by, west]),
        "who stands by is heard as before"
    );
    s.act(west, "eden:rise", None, BTreeMap::new());
    let heard = s.speak(west, "test:say", None);
    assert!(
        !heard.contains(&east),
        "on its feet it is not heard across the fire: {heard:?}"
    );
    let heard = s.speak(east, "test:say", None);
    assert!(!heard.contains(&west), "nor does it hear: {heard:?}");
}

/// Both places of each bench, and the log across the fire from the west one: whoever of them ordinary talk does not
/// reach is heard, and hears.
#[test]
fn i12145_every_place_round_the_fire_hears_the_others() {
    let mut scene = round_the_fire();
    let more = [id(111), id(112), id(113), id(114)];
    for (s, who) in scene.seats.iter_mut().zip(more) {
        s.who[1] = Some(who);
    }
    let log = id(115);
    scene.seats.push(Seats {
        at: [1_683, 1_081],
        yaw: 237,
        rows: vec![[0, 0, 700, 200, 0, 0, 400]],
        places: [(0, 0), (300, 0)],
        who: [Some(log), None],
    });
    let all: Vec<Id> = four().into_iter().chain(more).chain([log]).collect();
    let b = scene.bodies().unwrap();
    let mut far = 0;
    for who in &all {
        let hear = b.round(*who);
        for other in &all {
            let at = |id: Id| b.slots.held_place(id).unwrap().point;
            if sim::spots::flat(at(*who), at(*other)) > sim::speech::LEAVE {
                far += 1;
                assert!(hear.contains(other), "{who:?}: {hear:?}, not {other:?}");
            }
        }
        assert!(!hear.contains(who));
    }
    assert!(b.round(log).contains(&four()[2]), "the log and the bench");
    assert!(far > 20, "{far} pairs that talk does not reach");
}

/// One who sits by the fire with their back to it: heard, and hearing, as far as talk carries.
#[test]
fn i12145_a_back_to_the_fire_hears_no_farther() {
    let mut scene = round_the_fire();
    let [south, north, west, east] = four();
    scene.seats[3].yaw = 90;
    let [a, b, c, d] = scene.round([south, north, west, east]);
    assert!(a.contains(&north) && b.contains(&south), "{a:?} {b:?}");
    assert!([a, b, c].iter().all(|hear| !hear.contains(&east)));
    assert!(d.is_empty(), "{d:?}");
}

/// Whether two on benches hear each other, the second's place `to` mm from the first's: which way each faces, in
/// degrees, and what else stands there.
fn two(to: [i64; 2], [one, other]: [i64; 2], others: Vec<Other>) -> bool {
    let single = |at, yaw, who| Seats {
        places: [(0, 0), (400, 0)],
        ..bench(at, yaw, [Some(who), None])
    };
    let scene = Scene {
        seats: vec![single([0, 0], one, w1()), single(to, other, w2())],
        others,
        standing: Vec::new(),
    };
    let [a, b] = scene.round([w1(), w2()]);
    assert_eq!(a.contains(&w2()), b.contains(&w1()), "both or neither");
    a.contains(&w2())
}

/// Each has the other in front, up to 65 degrees to a side; beside each other, before one stage or on one side of a long
/// table, neither has. And no farther than 8 m.
#[test]
fn i12145_two_hear_each_other_when_each_has_the_other_in_front() {
    let across = |z| two([0, z], [0, 180], Vec::new());
    assert!(across(6_000) && across(8_000) && !across(8_010));
    let turned = |one, other: i64| two([0, 6_000], [one, 180 + other], Vec::new());
    assert!(turned(64, 0) && turned(-64, 64) && turned(0, -64));
    assert!(!turned(66, 0) && !turned(0, 66) && !turned(-66, 66));
    assert!(!two([6_000, 0], [0, 0], Vec::new()), "side by side");
    assert!(!two([0, 6_000], [0, 0], Vec::new()), "one behind the other");
}

/// What stands between them is not asked, Eden's table or a high cupboard: only a building has walls.
#[test]
fn i12145_a_table_or_a_cupboard_between_two_is_no_wall() {
    let between = |rows: &[Row]| {
        let it = Other {
            at: [0, 3_000],
            rows: rows.to_vec(),
        };
        two([0, 6_000], [0, 180], vec![it])
    };
    assert!(between(&TABLE));
    assert!(between(&[[0, 0, 1_000, 300, 0, 0, 2_100]]));
}

/// A thing of the test world's facts: under `under` (the facts' own words for what holds it), at `at` in its frame
/// (mm), turned by `yaw` (degrees), with `boxes`; Eden's bench and table with the places their facts give them.
fn fact(id: &str, under: &str, [x, z]: [i64; 2], yaw: i64, boxes: &[Row]) -> String {
    let pose = format!("[{x}, 0, {z}, {}]", yaw * 1000);
    let rows: Vec<String> = (boxes.iter())
        .map(|r| format!("{r:?}").replace(']', ", 0, 0]"))
        .collect();
    let world = match under {
        ON_THE_GROUND => format!(r#""world": {pose},"#),
        _ => String::new(),
    };
    let place = |n: u8, kind: &str, x: i64, y: i64, z: i64| {
        format!(
            r#"{{"n": {n}, "id": "{kind}-{n}", "kind": "{kind}", "at": [{x}, {y}, {z}], "yaw": 0, "capacity": 1}}"#
        )
    };
    let places = if *boxes == BENCH {
        vec![
            place(1, "seat", -400, 465, 20),
            place(2, "seat", 400, 465, 20),
        ]
    } else if *boxes == TABLE {
        vec![place(1, "surface", 0, 750, 0)]
    } else {
        Vec::new()
    };
    format!(
        r#"{{"id": "{id}", "def": "core-table@1", "ref": "core-table@1", {under}, "pose": {pose}, {world}
            "scale_ppm": 1000000, "name": "{id}", "solids": [{}], "slots": [{}]}}"#,
        rows.join(", "),
        places.join(", ")
    )
}

const ON_THE_GROUND: &str = r#""parent": null"#;

/// One who sits in the test world: who, on which thing, where on which floor (mm) and which way it faces (degrees).
struct Sits<'a> {
    who: Id,
    on: &'a str,
    floor: &'a str,
    at: [i64; 2],
    yaw: i64,
}

/// The test world with `things` in it besides its own, and those who sit there.
fn among(things: &[String], sits: &[Sits]) -> Bodies {
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let kind = format!(
        r#"{{"ref": "core-table@1", "hash": "{}", "name": "core:table", "form": "point", "layer": "solid",
            "door": false, "mesh": false, "slots": 0}}"#,
        "ab".repeat(32)
    );
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(parse(&kind).unwrap()),
            ("things", Json::Arr(a)) => a.extend(things.iter().map(|t| parse(t).unwrap())),
            _ => {}
        }
    }
    let (town, nodes) = town_from(&facts.to_json());
    let (mut placed, mut bodies, mut places) = (Placed::new(), Vec::new(), Vec::new());
    for s in sits {
        let (floor, facing) = (nodes[s.floor], turned(s.yaw));
        let from = |z: i64| {
            let at = Vec3::new(s.at[0] * 1000, 0, s.at[1] * 1000);
            at.plus(facing.rotate(Vec3::new(0, 0, z)).unwrap()).unwrap()
        };
        let at = from(0);
        places.push(PlaceAt {
            thing: nodes[s.on],
            place: Place {
                slot: 1,
                height: 450_000,
                stand: [0, 640_000],
            },
            point: Vec3::new(at.x, 450_000, at.z),
            facing,
            floor,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        });
        // From behind the seat, as `Scene` seats them.
        let on = Frame {
            node: floor,
            slot: None,
        };
        let behind = town.surfaces[&floor].place(s.who, on, from(-700_000), Quat::IDENTITY);
        bodies.push(behind.unwrap());
        let pose = Pose {
            frame: Frame {
                node: nodes[s.on],
                slot: Some(1),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        placed.insert(s.who, (pose, Some(Stance::Sit)));
    }
    let mut b = Bodies::new(town, 50_000).unwrap();
    for body in bodies {
        b.add_body_at(humanoid(), body, &placed).unwrap();
    }
    for p in places {
        b.add_place(p).unwrap();
    }
    let refused = b.seat_placed(&placed, &Default::default(), 0);
    assert!(refused.is_empty(), "seated: {refused:?}");
    b
}

/// A house at (-40, 20) m on the open ground, 11.8 by 5.8 m, with one room and `boxes` for walls.
fn house(boxes: &[Row]) -> String {
    let floor = "[[-5890, -2890], [5890, -2890], [5890, 2890], [-5890, 2890]]";
    let house = fact("house", ON_THE_GROUND, [-40_000, 20_000], 0, boxes);
    let house = house.strip_suffix('}').unwrap();
    format!(
        r#"{house}, "floors": [{{"level": 0, "y": 100, "polygon": {floor}}}],
            "rooms": [{{"id": "room", "name": "Room", "floor": 0, "pose": [0, 100, 0, 0], "height": 3020,
                "polygon": {floor}}}]}}"#
    )
}

/// Eden's market pavilion: ten posts and no wall.
fn posts() -> Vec<Row> {
    let post = |n: i64| {
        let (x, z) = (-5_850 + (n % 5) * 2_925, if n < 5 { -2_850 } else { 2_850 });
        [x, z, 120, 120, 0, 0, 3_200]
    };
    (0..10).map(post).collect()
}

/// Whether two on Eden's benches hear each other, in a world with `more` in it: each on `floor`, under what holds it
/// there, at a point of that floor (mm), facing a way (degrees).
fn on_benches(more: Vec<String>, floor: &str, two: [(&str, [i64; 2], [i64; 2], i64); 2]) -> bool {
    let mut things = more;
    let mut sits = Vec::new();
    for ((under, pose, at, yaw), (who, on)) in two.into_iter().zip([(w1(), "one"), (w2(), "two")]) {
        things.push(fact(on, under, pose, yaw, &BENCH));
        sits.push(Sits {
            who,
            on,
            floor,
            at,
            yaw,
        });
    }
    let b = among(&things, &sits);
    let (a, c) = (b.round(w1()), b.round(w2()));
    assert_eq!(a.contains(&w2()), c.contains(&w1()), "both or neither");
    a.contains(&w2())
}

/// In Eden's market pavilion, 5.6 m apart: facing each other over its floor they hear each other, with Eden's table
/// between them or none; looking out of it, back to back, they don't.
#[test]
fn i12145_two_facing_in_edens_pavilion_hear_each_other() {
    let inside = r#""parent": "house", "slot": {"room": "room"}"#;
    let heard = |out: bool, table: bool| {
        let mut more = vec![house(&posts())];
        if table {
            more.push(fact("table", inside, [0, 0], 0, &TABLE));
        }
        let (west, east) = if out { (270, 90) } else { (90, 270) };
        let at = |x: i64, yaw| (inside, [x, 0], [x, 0], yaw);
        on_benches(more, "house/floor-0", [at(-2_800, west), at(2_800, east)])
    };
    assert!(heard(false, false) && heard(false, true));
    assert!(!heard(true, false), "each looks out");
}

/// Two on the open ground, one on each side of a house, 7.8 m apart: they hear each other through a pavilion, which has
/// posts alone, and over a parapet, and not once it has a wall across.
#[test]
fn i12145_a_house_between_two_outside_ends_it() {
    let heard = |more: Option<Row>| {
        let mut boxes = posts();
        boxes.extend(more);
        // Between two of its posts.
        let at = |z: i64, yaw| (ON_THE_GROUND, [-38_600, z], [-38_600, z], yaw);
        on_benches(
            vec![house(&boxes)],
            "ground",
            [at(16_100, 0), at(23_900, 180)],
        )
    };
    assert!(heard(None), "between its posts");
    let wall = |top| [0, 0, 5_800, 60, 0, 0, top];
    assert!(heard(Some(wall(1_000))), "over a parapet");
    assert!(!heard(Some(wall(3_000))), "through a wall");
}

/// Two in one house, 5.3 m apart: in one room they hear each other, in two not through the wall between them, but
/// through the doorway in it.
#[test]
fn i12145_a_wall_between_two_rooms_ends_it() {
    // The building's own frame, mm; the north room's middle is at (500, 3000) in it, the east room's at (5500, 0).
    let north = r#""parent": "building", "slot": {"room": "r0c"}"#;
    let east = r#""parent": "building", "slot": {"room": "r0d"}"#;
    let in_north = |[x, z]: [i64; 2], yaw| (north, [x - 500, z - 3_000], [x, z], yaw);
    let in_east = |[x, z]: [i64; 2], yaw| (east, [x - 5_500, z], [x, z], yaw);
    let heard = |two| on_benches(Vec::new(), "building/floor-0", two);
    let one_room = [in_east([5_500, -2_650], 0), in_east([5_500, 2_650], 180)];
    assert!(heard(one_room), "in one room");
    let across = |z| [in_north([1_500, z], 90), in_east([6_800, z], 270)];
    assert!(!heard(across(5_000)), "the wall between them");
    assert!(heard(across(3_000)), "through the doorway");
}

/// Two small tables of a café side by side, two guests at each across from each other: the two outer ones face each
/// other 6 m apart, over both tables, and hear each other. Nobody else hears farther than talk carries.
#[test]
fn i12145_two_tables_side_by_side_join_the_two_who_face_each_other() {
    let [outer, inner, next, last] = four();
    let at = |x, yaw, who| Seats {
        places: [(0, 0), (400, 0)],
        ..bench([x, 0], yaw, [Some(who), None])
    };
    let scene = Scene {
        seats: vec![
            at(-3_000, 90, outer),
            at(-1_200, 270, inner),
            at(1_200, 90, next),
            at(3_000, 270, last),
        ],
        others: [-2_100, 2_100]
            .map(|x| Other {
                at: [x, 0],
                rows: TABLE.to_vec(),
            })
            .into(),
        standing: Vec::new(),
    };
    let [a, b, c, d] = scene.round(four());
    assert_eq!((a, d), (BTreeSet::from([last]), BTreeSet::from([outer])));
    assert!(b.is_empty() && c.is_empty(), "{b:?} {c:?}");
}

/// `n` fires 5.5 m apart in two rows, three benches with six Souls round each: more boxes near each than Eden's commons
/// has. And five thousand posts far off, more than twice what stands on Eden's ground: each look passes over them all.
fn fires(n: i64) -> Scene {
    let mut scene = Scene::default();
    for n in 0..n {
        let (x, z) = (-11_000 + (n % 5) * 5_500, -4_000 + (n / 5) * 8_000);
        let who = |k: i64| Some(id(u64::try_from(20_000 + 6 * n + k).unwrap()));
        for (k, (dx, dz, yaw)) in (0..).zip([(0, -2_600, 0), (0, 2_600, 180), (-2_600, 0, 90)]) {
            let sits = [who(2 * k), who(2 * k + 1)];
            scene.seats.push(bench([x + dx, z + dz], yaw, sits));
        }
        scene.others.push(Other {
            at: [x, z],
            rows: FIRE[..6].to_vec(),
        });
    }
    for n in 0..5_000_i64 {
        scene.others.push(Other {
            at: [60_000 + (n % 100) * 2_000, (n / 100) * 2_000],
            rows: vec![[0, 0, 100, 100, 0, 0, 1_000]],
        });
    }
    scene
}

/// Forty Souls in one hall as large as Eden's market with two hundred boxes for walls, as many as Eden's largest house
/// has, in four rows of ten: all of them facing its stage, or two rows facing the other two over 5 m of floor.
fn one_hall(facing: bool) -> Bodies {
    let inside = r#""parent": "house", "slot": {"room": "room"}"#;
    let mut boxes = posts();
    boxes.extend((0..190).map(|n: i64| {
        let (x, z) = (-5_700 + (n % 95) * 120, if n < 95 { -2_870 } else { 2_870 });
        [x, z, 60, 20, 0, 0, 3_000]
    }));
    let mut things = vec![house(&boxes)];
    let names: Vec<String> = (0..40).map(|n| format!("sits-{n}")).collect();
    let mut sits = Vec::new();
    for (n, on) in (0_i64..).zip(&names) {
        let (z, x) = (-2_250 + (n % 10) * 500, n / 10);
        let ([x, z], yaw) = match (facing, x) {
            (true, 0) => ([-3_900, z], 90),
            (true, 1) => ([-2_500, z], 90),
            (true, 2) => ([2_500, z], 270),
            (true, _) => ([3_900, z], 270),
            (false, x) => ([-3_600 + x * 1_600, z], 90),
        };
        things.push(fact(on, inside, [x, z], yaw, &[CHAIR]));
        let who = id(u64::try_from(20_000 + n).unwrap());
        sits.push(Sits {
            who,
            on,
            floor: "house/floor-0",
            at: [x, z],
            yaw,
        });
    }
    among(&things, &sits)
}

/// A chair without a back.
const CHAIR: Row = [0, 0, 180, 180, 0, 15, 425];

/// What it costs to work out for one line, each of those who sit asked in turn. A step of the world is 50 ms, and at two
/// lines a second one step in ten has a line.
/// `cargo test --release -p worldd --test acts i12145_cost -- --ignored --nocapture` prints it.
#[test]
#[ignore = "prints times"]
// It measures what the work takes on the machine: real time.
#[allow(clippy::disallowed_methods)]
fn i12145_cost() {
    for (what, b, n) in [
        ("ten fires", fires(10).bodies().unwrap(), 60),
        ("a hall before its stage", one_hall(false), 40),
        ("a hall face to face", one_hall(true), 40),
    ] {
        let (mut sum, mut most, mut heard) = (0, 0, 0);
        for s in (20_000..20_000 + n).map(id) {
            assert!(b.slots.spot_of(s).is_some(), "{s:?} sits");
            heard += b.round(s).len();
            let from = std::time::Instant::now();
            for _ in 0..200 {
                std::hint::black_box(b.round(s));
            }
            let ns = from.elapsed().as_nanos() / 200;
            (sum, most) = (sum + ns, ns.max(most));
        }
        let each = sum / u128::from(n);
        println!(
            "{what}: {n} sit, {each} ns a line, the dearest {most} ns, {heard} hearers in all"
        );
    }
}

/// Sixty in six rows of ten, three of them facing the other three over 5 m of open ground: whoever says something, up to
/// thirty have it in front and are asked about.
fn face_to_face() -> Scene {
    let mut scene = fires(10);
    let who = |n: i64| Some(id(u64::try_from(20_000 + n).unwrap()));
    for (n, s) in (0_i64..).zip(&mut scene.seats) {
        let (row, x) = (n / 5, -3_000 + (n % 5) * 1_500);
        let (z, yaw) = if row < 3 {
            (-2_500 - row * 1_400, 0)
        } else {
            (2_500 + (row - 3) * 1_400, 180)
        };
        *s = bench([x, z], yaw, [who(2 * n), who(2 * n + 1)]);
        s.rows = vec![CHAIR];
    }
    scene.others.retain(|o| o.rows.len() == 1);
    scene
}

/// The world's own clock while sixty who sit talk, two lines a second for ten minutes of its time: what a step takes,
/// and each of its parts. For a run beside one of the code before, by turns.
#[test]
#[ignore = "prints times"]
fn i12145_clock() {
    for (what, scene) in [("ten fires", fires(10)), ("face to face", face_to_face())] {
        let entry = seats_entry(scene.seats[0].places);
        let (replica, kinds) = (scene.replica(), vec![(BAR, entry)]);
        let all: Vec<Id> = (20_000..20_060).map(id).collect();
        let bodies = move || scene.bodies();
        let mut s = Served::start_timed(replica, bodies, kinds, all.clone(), Some(10));
        for n in 0..1_200 {
            s.speak(all[n * 7 % 60], "test:say", None);
        }
        let h = s.health();
        println!("{what}: ticks {:?}", h.get("ticks"));
        println!("{what}: phases {:?}", h.get("phases"));
    }
}
