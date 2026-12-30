//! #12145: who sits round one thing hears the others. Four benches stand about a fire as Eden's do, 6 and 7 m from the
//! one across, and ordinary talk carries 5 m: a line said on one never reached the bench across the fire. The world's
//! own bodies on their benches, and once the whole way, from a Soul's say to what each of the others is sent.
use super::seated_hearing::Served;
use super::*;
use replica::moves::Place;
use sim::controller::Stance;
use sim::slots::PlaceAt;
use worldd::bodies::Placed;
use worldd::round::Kept;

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
/// Eden's festival stage: its deck, the two posts at the back and the wall between them.
const STAGE: [Row; 4] = [
    [0, 0, 3_970, 2_470, 0, 30, 870],
    [-3_900, -2_300, 120, 120, 0, 900, 4_900],
    [3_900, -2_300, 120, 120, 0, 900, 4_900],
    [0, -2_400, 3_800, 20, 0, 1_000, 4_800],
];
/// Eden's campfire: its sticks and the three logs laid round it.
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

    /// Who hears each of `speakers` for sitting round one thing with it.
    fn round<const N: usize>(&self, speakers: [Id; N]) -> [BTreeSet<Id>; N] {
        let b = self.bodies().unwrap();
        speakers.map(|s| round(&b, s))
    }
}

/// Who hears `speaker` for sitting round one thing with it, asked once by itself.
fn round(b: &Bodies, speaker: Id) -> BTreeSet<Id> {
    b.round(&mut Kept::default(), speaker)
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

/// Both seats of each bench, and what lies between a bench and the fire: a rug and a bag somebody put down.
#[test]
fn i12145_a_rug_and_a_bag_before_a_bench_are_looked_past() {
    let mut scene = round_the_fire();
    let more = [id(111), id(112), id(113), id(114)];
    for (s, who) in scene.seats.iter_mut().zip(more) {
        s.who[1] = Some(who);
    }
    scene.others.push(Other {
        at: [0, -2_400],
        rows: vec![[0, 0, 800, 200, 0, 0, 40]],
    });
    scene.others.push(Other {
        at: [400, -2_000],
        rows: vec![[0, 0, 150, 150, 0, 0, 350]],
    });
    let all: Vec<Id> = four().into_iter().chain(more).collect();
    let b = scene.bodies().unwrap();
    for who in &all {
        let far = |o: &&Id| {
            let at = |b: &Bodies, id: Id| b.slots.held_place(id).unwrap().point;
            let (p, q) = (at(&b, *who), at(&b, **o));
            sim::spots::flat(p, q) > sim::speech::LEAVE
        };
        let must: BTreeSet<Id> = all.iter().filter(far).copied().collect();
        let hear = round(&b, *who);
        assert!(
            !must.is_empty() && must.is_subset(&hear),
            "{who:?}: {hear:?} of {must:?}"
        );
        assert!(!hear.contains(who));
    }
}

/// One who sits by the fire with their back to it is not round it: heard, and hearing, as far as talk carries.
#[test]
fn i12145_a_back_to_the_fire_is_not_round_it() {
    let mut scene = round_the_fire();
    let [south, north, west, east] = four();
    scene.seats[3].yaw = 90;
    let [a, b, c, d] = scene.round([south, north, west, east]);
    assert!(a.contains(&north) && b.contains(&south), "{a:?} {b:?}");
    assert!([a, b, c].iter().all(|hear| !hear.contains(&east)));
    assert!(d.is_empty(), "{d:?}");
}

/// A long table with four benches: heard up to 8 m along it and across it, and no farther.
#[test]
fn i12145_a_long_table_is_heard_along_up_to_8_m() {
    let who: Vec<Id> = (120..128).map(id).collect();
    let pair = |n: usize| [Some(who[2 * n]), Some(who[2 * n + 1])];
    // Seats at -4.4 and -3.6, at -0.3 and 0.5 and at 3.0 and 3.8 m on one side, at 4.4 and 3.6 m on the other.
    let scene = Scene {
        seats: vec![
            bench([-4_000, -1_000], 0, pair(0)),
            bench([100, -1_000], 0, pair(1)),
            bench([3_400, -1_000], 0, pair(2)),
            bench([4_000, 1_000], 180, pair(3)),
        ],
        others: vec![Other {
            at: [0, 0],
            rows: vec![[0, 0, 5_000, 450, 0, 700, 750]],
        }],
        standing: Vec::new(),
    };
    let [first, second] = scene.round([who[0], who[1]]);
    // From -4.4 m: 4.1, 4.9 and 7.4 m along; 8.2 m along and 8.2 and 9.0 m across are too far.
    assert_eq!(first, BTreeSet::from([who[2], who[3], who[4]]));
    // From -3.6 m: 4.1, 6.6 and 7.4 m along, 7.5 m across; 8.2 m across is too far.
    assert_eq!(second, BTreeSet::from([who[3], who[4], who[5], who[7]]));
}

/// A table with places of its own at its ends: they face it, so it is what they sit round.
#[test]
fn i12145_places_of_the_thing_itself_count() {
    let table = |turns: [i64; 2]| Scene {
        seats: vec![Seats {
            at: [0, 0],
            yaw: 0,
            rows: vec![[0, 0, 2_000, 400, 0, 0, 750]],
            places: [(-3_000, turns[0]), (3_000, turns[1])],
            who: [Some(w1()), Some(w2())],
        }],
        ..Scene::default()
    };
    let [a, b] = table([90, 270]).round([w1(), w2()]);
    assert_eq!((a, b), (BTreeSet::from([w2()]), BTreeSet::from([w1()])));
    // Side by side on it, facing away over open ground: 6 m apart, as far as two on one long bench are.
    let [a, b] = table([0, 0]).round([w1(), w2()]);
    assert!(a.is_empty() && b.is_empty(), "{a:?} {b:?}");
}

/// Nothing between two benches, two things of their own, or a wall nobody sees over: nobody is heard farther than talk
/// carries. The last with a low box in place of the wall, to show that it is the wall that ends it.
#[test]
fn i12145_nothing_a_thing_each_and_a_wall_join_nobody() {
    let two = |others: Vec<Other>| {
        let scene = Scene {
            seats: vec![
                bench([0, -3_000], 0, [Some(w1()), None]),
                bench([0, 3_000], 180, [None, Some(w2())]),
            ],
            others,
            standing: Vec::new(),
        };
        let [a, b] = scene.round([w1(), w2()]);
        assert_eq!(a.contains(&w2()), b.contains(&w1()), "both or neither");
        a.contains(&w2())
    };
    let boxed = |z: i64, top: i64| Other {
        at: [0, z],
        rows: vec![[0, 0, 2_000, 100, 0, 0, top]],
    };
    assert!(!two(Vec::new()), "nothing between them");
    assert!(
        !two(vec![boxed(-1_500, 700), boxed(1_500, 700)]),
        "a thing each"
    );
    assert!(!two(vec![boxed(0, 2_400)]), "a wall");
    assert!(two(vec![boxed(0, 700)]), "one low thing");
    let table = Other {
        at: [0, 0],
        rows: TABLE.to_vec(),
    };
    assert!(two(vec![table]), "Eden's table");
}

/// The boxes about a speaker are kept from line to line, and read anew once their floor was cut again: a table set down
/// between two is sat round from the next line on.
#[test]
fn i12145_what_stands_about_is_read_anew_when_the_floor_changes() {
    let world = |others: Vec<Other>| {
        let scene = Scene {
            seats: vec![
                bench([0, -3_000], 0, [Some(w1()), None]),
                bench([0, 3_000], 180, [None, Some(w2())]),
            ],
            others,
            standing: Vec::new(),
        };
        scene.bodies().unwrap()
    };
    let table = Other {
        at: [0, 0],
        rows: TABLE.to_vec(),
    };
    let (bare, mut set) = (world(Vec::new()), world(vec![table]));
    let mut kept = Kept::default();
    assert!(bare.round(&mut kept, w1()).is_empty());
    // As the change that sets it down leaves the floor.
    set.town.versions.bump([&ground()]);
    assert_eq!(set.round(&mut kept, w1()), BTreeSet::from([w2()]));
}

/// Two benches side by side before Eden's stage, 6 m from one sitter to the other: both have the stage in front, and hear
/// each other. One who sits on a bench behind them has that one in front, and is heard as far as talk carries.
#[test]
fn i12145_two_before_one_stage_hear_each_other() {
    let (left, right, behind) = (w1(), w2(), id(131));
    let scene = Scene {
        seats: vec![
            bench([-2_600, 0], 0, [Some(left), None]),
            bench([2_600, 0], 0, [None, Some(right)]),
            bench([2_600, -1_500], 0, [None, Some(behind)]),
        ],
        // Its front is toward them.
        others: vec![Other {
            at: [0, 4_800],
            rows: (STAGE.iter())
                .map(|[x, z, hx, hz, yaw, y0, y1]| [*x, -z, *hx, *hz, *yaw, *y0, *y1])
                .collect(),
        }],
        standing: Vec::new(),
    };
    let [a, b, c] = scene.round([left, right, behind]);
    assert_eq!((a, b), (BTreeSet::from([right]), BTreeSet::from([left])));
    assert!(c.is_empty(), "{c:?}");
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
const IN_THE_PAVILION: &str = r#""parent": "pavilion""#;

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

/// Two benches that are parts of one pavilion, 5.6 m apart: that the pavilion is the same joins nobody, whether they
/// look out over its rails or at each other over its bare floor. A table between them does, one of the pavilion's own or
/// one that stands there.
#[test]
fn i12145_a_larger_thing_that_holds_the_seats_is_not_sat_round() {
    let rails = [
        [0, -3_900, 3_500, 50, 0, 0, 900],
        [0, 3_900, 3_500, 50, 0, 0, 900],
        [-3_900, -3_900, 100, 100, 0, 0, 2_500],
        [3_900, -3_900, 100, 100, 0, 0, 2_500],
        [-3_900, 3_900, 100, 100, 0, 0, 2_500],
        [3_900, 3_900, 100, 100, 0, 0, 2_500],
    ];
    let (x, z) = (-40_000, 20_000);
    let heard = |out: bool, more: Option<String>| {
        let (south, north) = if out { (180, 0) } else { (0, 180) };
        let mut things = vec![
            fact("pavilion", ON_THE_GROUND, [x, z], 0, &rails),
            fact("one", IN_THE_PAVILION, [0, -2_800], south, &BENCH),
            fact("two", IN_THE_PAVILION, [0, 2_800], north, &BENCH),
        ];
        things.extend(more);
        let sits = |who, on, dz, yaw| Sits {
            who,
            on,
            floor: "ground",
            at: [x, z + dz],
            yaw,
        };
        let b = among(
            &things,
            &[
                sits(w1(), "one", -2_800, south),
                sits(w2(), "two", 2_800, north),
            ],
        );
        let (a, c) = (round(&b, w1()), round(&b, w2()));
        assert_eq!(a.contains(&w2()), c.contains(&w1()), "both or neither");
        a.contains(&w2())
    };
    assert!(!heard(true, None), "each looks out over a rail");
    assert!(!heard(false, None), "nothing between them but the floor");
    let own = fact("table", IN_THE_PAVILION, [0, 0], 0, &TABLE);
    assert!(heard(false, Some(own)), "round the pavilion's own table");
    let stands = fact("table", ON_THE_GROUND, [x, z], 0, &TABLE);
    assert!(
        heard(false, Some(stands)),
        "round a table that stands in it"
    );
}

/// Two on Eden's benches in Eden's market pavilion, 5.6 m apart, which has a floor of its own: over that floor they hear
/// each other as far as talk carries, round Eden's table in it both hear every line.
#[test]
fn i12145_a_table_in_edens_pavilion_is_sat_round_and_its_floor_is_not() {
    let post = |n: i64| {
        let (x, z) = (-5_850 + (n % 5) * 2_925, if n < 5 { -2_850 } else { 2_850 });
        format!("[{x}, {z}, 120, 120, 0, 0, 3200, 4, 0]")
    };
    let posts: Vec<String> = (0..10).map(post).collect();
    let floor = "[[-5890, -2890], [5890, -2890], [5890, 2890], [-5890, 2890]]";
    let pavilion = format!(
        r#"{{"id": "pavilion", "def": "core-table@1", "ref": "core-table@1", "parent": null,
            "pose": [-40000, 0, 20000, 0], "world": [-40000, 0, 20000, 0], "scale_ppm": 1000000, "name": "pavilion",
            "solids": [{}], "floors": [{{"level": 0, "y": 100, "polygon": {floor}}}],
            "rooms": [{{"id": "pavilion", "name": "Pavilion", "floor": 0, "pose": [0, 100, 0, 0], "height": 3020,
                "polygon": {floor}}}]}}"#,
        posts.join(", ")
    );
    let inside = r#""parent": "pavilion", "slot": {"room": "pavilion"}"#;
    let heard = |table: bool| {
        let mut things = vec![
            pavilion.clone(),
            fact("one", inside, [-2_800, 0], 90, &BENCH),
            fact("two", inside, [2_800, 0], 270, &BENCH),
        ];
        if table {
            things.push(fact("table", inside, [0, 0], 0, &TABLE));
        }
        let sits = |who, on, x, yaw| Sits {
            who,
            on,
            floor: "pavilion/floor-0",
            at: [x, 0],
            yaw,
        };
        let b = among(
            &things,
            &[sits(w1(), "one", -2_800, 90), sits(w2(), "two", 2_800, 270)],
        );
        let (a, c) = (round(&b, w1()), round(&b, w2()));
        assert_eq!(a.contains(&w2()), c.contains(&w1()), "both or neither");
        a.contains(&w2())
    };
    assert!(!heard(false), "nothing between them but the floor");
    assert!(heard(true), "round the table");
}

/// Two in one house. In one room, a table between them: they hear each other 6 m apart. The table in the next room, the
/// wall between the rooms before one of them: that wall ends it, though the table is the first thing on the floor before
/// both.
#[test]
fn i12145_a_wall_between_two_rooms_ends_it() {
    // The building's own frame, mm; the north room's middle is at (500, 3000) in it, the east room's at (5500, 0).
    let north = r#""parent": "building", "slot": {"room": "r0c"}"#;
    let east = r#""parent": "building", "slot": {"room": "r0d"}"#;
    let in_north = |[x, z]: [i64; 2]| (north, [x - 500, z - 3_000]);
    let in_east = |[x, z]: [i64; 2]| (east, [x - 5_500, z]);
    let heard = |table_at: [i64; 2], one: ([i64; 2], i64), two: ([i64; 2], i64)| {
        let room = |at: [i64; 2]| {
            if at[0] < 3_000 {
                in_north(at)
            } else {
                in_east(at)
            }
        };
        let put = |id: &str, at: [i64; 2], yaw: i64, rows: &[Row]| {
            let (under, at) = room(at);
            fact(id, under, at, yaw, rows)
        };
        let things = [
            put("table", table_at, 0, &TABLE),
            put("one", one.0, one.1, &BENCH),
            put("two", two.0, two.1, &BENCH),
        ];
        let sits = |who, on, (at, yaw)| Sits {
            who,
            on,
            floor: "building/floor-0",
            at,
            yaw,
        };
        let b = among(&things, &[sits(w1(), "one", one), sits(w2(), "two", two)]);
        let (a, c) = (round(&b, w1()), round(&b, w2()));
        assert_eq!(a.contains(&w2()), c.contains(&w1()), "both or neither");
        a.contains(&w2())
    };
    let one_room = heard([5_500, 0], ([5_500, -3_000], 0), ([5_500, 3_000], 180));
    assert!(one_room, "a table between them in one room");
    let two_rooms = heard([4_600, 5_000], ([1_500, 5_000], 90), ([6_800, 5_000], 270));
    assert!(!two_rooms, "the wall between the rooms is before the table");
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

/// Eighteen round three fires, and forty-two before one stage in three rows, on mats a sitter looks over: all of them
/// have the stage first in front, so each line of theirs asks about all who sit there.
fn one_stage() -> Scene {
    let mut scene = fires(3);
    for n in 0..21_i64 {
        let who = |k: i64| Some(id(u64::try_from(20_018 + 2 * n + k).unwrap()));
        let at = [-6_000 + (n % 7) * 2_000, 6_000 + (n / 7) * 1_100];
        scene.seats.push(Seats {
            rows: vec![MAT],
            ..bench(at, 0, [who(0), who(1)])
        });
    }
    scene.others.push(Other {
        at: [0, 10_600],
        rows: vec![[0, 0, 7_000, 1_000, 0, 30, 870]],
    });
    scene
}

/// A mat for two.
const MAT: Row = [0, 0, 750, 200, 0, 0, 80];
/// A chair: its four legs' ends as two boxes, and its back.
const CHAIR: [Row; 3] = [
    [-200, 0, 20, 200, 0, 15, 425],
    [200, 0, 20, 200, 0, 15, 425],
    [0, -218, 220, 30, 0, 425, 871],
];

/// Forty Souls in one hall, four rows of ten, `step` mm from one to the next, all facing its stage, each on a thing of
/// its own with `rows` for boxes; and a hundred more things that stand about in the hall.
fn one_hall(rows: &[Row], step: i64) -> Bodies {
    let on_the_floor = r#""parent": "hall", "slot": {"room": "hall"}"#;
    let names: Vec<String> = (0..40).map(|n| format!("sits-{n}")).collect();
    let stage = [[0, 0, 3_970, 2_470, 0, 30, 870]];
    let mut things = vec![fact("stage", on_the_floor, [0, 14_470], 180, &stage)];
    let at = |n: usize| {
        let n = i64::try_from(n).unwrap();
        [-3_150 + (n % 10) * 700, 10_800 - (n / 10) * step]
    };
    for (n, name) in names.iter().enumerate() {
        things.push(fact(name, on_the_floor, at(n), 0, rows));
    }
    for n in 0..100_i64 {
        let at = [-13_000 + (n % 20) * 1_300, -18_000 + (n / 20) * 1_500];
        things.push(fact(&format!("stands-{n}"), on_the_floor, at, 0, &TABLE));
    }
    let sits: Vec<Sits> = (names.iter().enumerate())
        .map(|(n, on)| Sits {
            who: id(20_000 + n as u64),
            on,
            floor: "hall/floor-0",
            at: at(n),
            yaw: 0,
        })
        .collect();
    among(&things, &sits)
}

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
        ("one stage in the open", one_stage().bodies().unwrap(), 60),
        ("a hall with chairs", one_hall(&CHAIR, 1_600), 40),
        ("a hall with mats", one_hall(&[MAT], 700), 40),
    ] {
        let mut kept = Kept::default();
        // What the first line after a change of the floor costs: the boxes are read anew for it.
        let from = std::time::Instant::now();
        std::hint::black_box(b.round(&mut kept, id(20_000)));
        let first = from.elapsed().as_nanos();
        let (mut sum, mut most, mut heard) = (0, 0, 0);
        for s in (20_000..20_000 + n).map(id) {
            assert!(b.slots.spot_of(s).is_some(), "{s:?} sits");
            heard += b.round(&mut kept, s).len();
            let from = std::time::Instant::now();
            for _ in 0..200 {
                std::hint::black_box(b.round(&mut kept, s));
            }
            let ns = from.elapsed().as_nanos() / 200;
            (sum, most) = (sum + ns, ns.max(most));
        }
        let each = sum / u128::from(n);
        println!(
            "{what}: {n} sit, {each} ns a line, the dearest {most} ns, the first {first} ns, {heard} hearers in all"
        );
    }
}

/// The world's own clock while sixty who sit talk, two lines a second for ten minutes of its time: what a step takes,
/// and each of its parts. For a run beside one of the code before, by turns.
#[test]
#[ignore = "prints times"]
fn i12145_clock() {
    for (what, scene) in [("ten fires", fires(10)), ("one stage", one_stage())] {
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
