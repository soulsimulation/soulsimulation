//! #12145: who sits round one thing hears the others. Four benches stand about a fire as Eden's do, 6 and 7 m from the
//! one across, and ordinary talk carries 5 m: a line said on one never reached the bench across the fire. The world's
//! own bodies on their benches, and once the whole way, from a Soul's say to what each of the others is sent.
use super::seated_hearing::Served;
use super::*;
use replica::moves::Place;
use sim::controller::Stance;
use sim::slots::PlaceAt;
use worldd::bodies::Placed;

/// One box of a thing: its middle, half sizes, turn, foot and top, as a thing's record lists them, mm.
type Row = [i64; 7];

/// Eden's bench: its four legs' ends and its back, which stand a little before and behind who sits on it.
const BENCH: [Row; 4] = [
    [-720, 0, 20, 235, 0, 15, 425],
    [720, 0, 20, 235, 0, 15, 425],
    [0, -218, 750, 52, 0, 369, 625],
    [0, -262, 750, 52, 0, 615, 871],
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

fn all_but(all: &[Id], one: Id) -> BTreeSet<Id> {
    all.iter().copied().filter(|b| *b != one).collect()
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
    let [south, _, west, _] = four();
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
    s.act(south, "eden:rise", None, BTreeMap::new());
    let heard = s.speak(south, "test:say", None);
    assert!(
        !heard.contains(&four()[1]),
        "on its feet it is not heard across the fire: {heard:?}"
    );
    let heard = s.speak(four()[1], "test:say", None);
    assert!(!heard.contains(&south), "nor does it hear: {heard:?}");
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
        let hear = b.round(*who);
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
}

/// What it costs to work out, with 60 Souls round ten fires, each saying a line every half a minute (two a second) or
/// all at once. `cargo test --release -p worldd --test acts i12145_cost -- --ignored --nocapture` prints it.
#[test]
#[ignore = "prints times"]
fn i12145_cost() {
    let mut scene = Scene::default();
    // Six to a fire, ten fires in two rows 5.5 m apart: more boxes near each than Eden's commons has.
    for n in 0..10_i64 {
        let (x, z) = (-11_000 + (n % 5) * 5_500, -4_000 + (n / 5) * 8_000);
        let who = |k: i64| Some(id(u64::try_from(500 + 6 * n + k).unwrap()));
        for (k, (dx, dz, yaw)) in (0..).zip([(0, -2_600, 0), (0, 2_600, 180), (-2_600, 0, 90)]) {
            let sits = [who(2 * k), who(2 * k + 1)];
            scene.seats.push(bench([x + dx, z + dz], yaw, sits));
        }
        scene.others.push(Other {
            at: [x, z],
            rows: FIRE[..6].to_vec(),
        });
    }
    // And five thousand posts far off, more than twice what stands on Eden's ground: each look passes over them all.
    for n in 0..5_000_i64 {
        scene.others.push(Other {
            at: [60_000 + (n % 100) * 2_000, (n / 100) * 2_000],
            rows: vec![[0, 0, 100, 100, 0, 0, 1_000]],
        });
    }
    let b = scene.bodies().unwrap();
    let all: Vec<Id> = (500..560).map(id).collect();
    let mut heard = 0;
    let from = std::time::Instant::now();
    for _ in 0..200 {
        heard += all.iter().map(|s| b.round(*s).len()).sum::<usize>();
    }
    let each = from.elapsed() / (200 * 60);
    println!("60 sit: {each:?} a line, {heard} hearers in all; a step of the world is 50 ms");
}
