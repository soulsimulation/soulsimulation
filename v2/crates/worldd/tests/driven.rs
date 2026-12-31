//! #4932 in a served world: a thing whose entry says it is driven on level ground travels, by one rule for them all.
//!
//! N2's test world (`testworld::generate`), served by `worldd serve` from `worldd seed` with the library's entries as
//! they are (`content/kinds`), with driven things on the open square (their entries' `vehicle`), a wall 60 m long across its
//! way, a pen with no gate and an alley 2.2 m wide. Two Souls act through the world's socket, as the gateway would send
//! their intents. No mind runs.
//!
//! **The check** ([`Ride`]): where the thing is at every tick of the ride, read from the log as every copy of the world
//! reads it: the pose it was put at, or the course it is on at that time. No tick moves it farther than its entry's
//! speed allows, no tick has any of its outline in a wall, and none has it nearer to the other Soul than that Soul is
//! wide. Its rider is in its slot all along.
//!
//! `cargo test -p worldd --test driven -- --nocapture` from `v2/` (a world each, about three minutes).

// Served worlds on the real clock: their log is waited for in real time.
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use replica::effects::{Actor, Body, Cause, Change, TransferRec};
use replica::encode::{Name, Value, decode, encode};
use replica::host::F_LETS_BY;
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::Vec3;
use replica::rules::json::{self, Value as Json};
use replica::schedule::course::{Course, Table};
use replica::schedule::{F_COURSE, F_STEER};
use replica::sky::int;
use replica::time::Micros;
use replica::world_model::show;
use sim::courses::driven::{Make, Pose, Swept, pose_of};
use sim::ground::scene::Solid;
use worldd::answers::{self, JOIN};
use worldd::engine::driven::{Does, order_of};

mod body_steps;
use body_steps::{Row, flat, jumps, parts, rows};
mod in_time;
mod one_place;
use testkit::world_child;
use world_child::SpawnWorld;

/// The world's end of the gateway's socket, as one Soul: its socket, id, last sequence and the world's lineage.
struct Client(UnixStream, Id, u64, Scope);

type Answer = Result<(), String>;

impl Client {
    fn act(&mut self, verb: &str, target: Option<Id>, parameters: BTreeMap<u64, Value>) -> Answer {
        self.send(verb, target, parameters);
        self.answer(verb)
    }

    fn send(&mut self, verb: &str, target: Option<Id>, parameters: BTreeMap<u64, Value>) {
        self.send_by(answers::now() + 300_000_000, verb, target, parameters);
    }

    /// The same, of an act that is to be answered by the world's time `expiry`.
    fn send_by(
        &mut self,
        expiry: Micros,
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) {
        self.2 += 1;
        let i = Intent {
            actor: Actor::Soul(self.1),
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters,
            sequence: self.2,
            basis: Version {
                lineage: self.3,
                zone: Id::new(self.3, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&i.to_value()).unwrap();
        let len = u32::try_from(bytes.len()).unwrap();
        self.0.write_all(&len.to_be_bytes()).unwrap();
        self.0.write_all(&bytes).unwrap();
    }

    /// The answer to what was sent last; a progress answer (kind 3 with the µs left) is read past.
    fn answer(&mut self, verb: &str) -> Answer {
        let a = loop {
            let mut len = [0u8; 4];
            self.0.read_exact(&mut len).expect("an answer");
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            self.0.read_exact(&mut frame).unwrap();
            let Value::Map(mut m) = decode(&frame).unwrap().value else {
                panic!("a frame")
            };
            let Some(Value::Map(a)) = m.remove(&2) else {
                panic!("an answer")
            };
            let progress = (a.get(&3), a.get(&answers::LEFT));
            if !matches!(progress, (Some(Value::Uint(3)), Some(Value::Uint(_)))) {
                break a;
            }
        };
        let answer = match (a.get(&3), a.get(&4)) {
            (Some(Value::Uint(1)), _) => Ok(()),
            (Some(Value::Uint(2)), Some(Value::Text(t))) => {
                let why = match a.get(&8) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    _ => "no words".to_owned(),
                };
                Err(format!("{}: {why}", t.as_str()))
            }
            other => panic!("an answer: {other:?}"),
        };
        println!("{verb}: {answer:?}");
        answer
    }

    fn done(&mut self, verb: &str, target: Id, parameters: BTreeMap<u64, Value>) {
        let done = self.act(verb, Some(target), parameters);
        assert!(done.is_ok(), "{verb}: {done:?}");
    }

    fn form(&mut self, form: &str, thing: Id) {
        self.done(&format!("eden:{form}"), thing, BTreeMap::new());
    }
}

/// A served world; ended when dropped.
struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(dir: &Path) -> Served {
    serve_with(dir, &[])
}

fn serve_with(dir: &Path, args: &[&str]) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .args(args)
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    print!("serve: {line}");
    // The world's stdout stays read: with the pipe closed, its next line would panic the thread that wrote it.
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

fn connect(dir: &Path, n: u64, seq: u64, lineage: Scope) -> Client {
    let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
    Client(s, Id::new(Scope([0xc1; 16]), n).unwrap(), seq, lineage)
}

/// The boxes on the ground, by name: the middle and half of each, mm, all 2 m high. The wall lies across the way south
/// of the square; the pen has no gate; the alley is 2.2 m wide and 10 m long; the post stands at the far end of the
/// world's ground, which goes no farther than what stands on it.
const BOXES: [(&str, [i64; 2], [i64; 2]); 8] = [
    ("post", [45_000, -300_000], [100, 100]),
    ("wall", [25_000, -100_000], [30_000, 200]),
    ("pen-north", [-20_000, -60_000], [4_000, 100]),
    ("pen-south", [-20_000, -68_000], [4_000, 100]),
    ("pen-west", [-24_000, -64_000], [100, 4_000]),
    ("pen-east", [-16_000, -64_000], [100, 4_000]),
    ("alley-west", [-2_100, -50_000], [1_000, 5_000]),
    ("alley-east", [2_100, -50_000], [1_000, 5_000]),
];

/// Boxes far out, so that the ground of a world with one car alone has room for a kilometre.
const FAR_OUT: [(&str, [i64; 2], [i64; 2]); 2] = [
    ("far-south", [340_000, -340_000], [100, 100]),
    ("far-north", [340_000, 215_000], [100, 100]),
];

/// Two blocks with a street 4.4 m wide and 60 m long between them, in a world with [`STREET_CARS`]: two cars cannot pass
/// each other in it. The way round a block is twice as long, so both take the street.
const STREET: [(&str, [i64; 2], [i64; 2]); 2] = [
    ("block-west", [67_800, -180_000], [30_000, 30_000]),
    ("block-east", [132_200, -180_000], [30_000, 30_000]),
];

/// Three huts on the open ground, in a world with a [`HUT_CAR`] or a [`HUT_BICYCLE`].
const HUTS: [(&str, [i64; 2], [i64; 2]); 3] = [
    ("hut-north", [40_000, -20_000], [1_000, 1_000]),
    ("hut-long", [70_000, -50_000], [1_500, 1_000]),
    ("hut-far", [25_000, -80_000], [800, 1_200]),
];

/// A yard 18 m a side with three gates 2.7 m wide, in a world with a [`in_time::YARD_CAR`]: it fits through each, and has no
/// room there beside it for whoever steps off, so no way into the yard is found.
const YARD: [(&str, [i64; 2], [i64; 2]); 7] = [
    ("yard-north", [55_000, -31_000], [9_200, 200]),
    ("yard-south-west", [49_725, -49_000], [3_925, 200]),
    ("yard-south-east", [60_275, -49_000], [3_925, 200]),
    ("yard-west-north", [46_000, -34_725], [200, 3_925]),
    ("yard-west-south", [46_000, -45_275], [200, 3_925]),
    ("yard-east-north", [64_000, -34_725], [200, 3_925]),
    ("yard-east-south", [64_000, -45_275], [200, 3_925]),
];

/// Two roads 8 m wide that meet, in a world with [`ROAD_CAR`]: their lines, mm. Both are driven in both directions, on the
/// right.
const ROADS: [(&str, [[i64; 2]; 2]); 2] = [
    ("road-north", [[80_000, 10_000], [80_000, -140_000]]),
    ("road-east", [[60_000, -140_000], [190_000, -140_000]]),
];
const ROAD_WIDE: i64 = 8_000;

/// Where the first driven thing stands at the start, mm.
const START: [i64; 2] = [20_000, 22_000];

/// A thing of the library that is driven, as it stands in the seeded world: its name, its kind there, where, its own
/// box there (none: it lies on no walkers' map), and what its entry says of its size, its turn and its speed, mm.
#[derive(Clone, Copy)]
struct Thing {
    name: &'static str,
    kind: &'static str,
    at: [i64; 2],
    /// How it is turned, mdeg.
    yaw: i64,
    solid: &'static str,
    half: [i64; 2],
    turn: Option<i64>,
    speed: i64,
}

const BICYCLE: Thing = Thing {
    name: "bicycle",
    kind: "core-bicycle",
    at: START,
    yaw: 0,
    solid: "[0, 0, 100, 850, 0, 0, 1000, 0, 0]",
    half: [275, 900],
    turn: None,
    speed: 5_000,
};

const CAR: Thing = Thing {
    name: "car",
    kind: "core-open-car",
    at: START,
    yaw: 0,
    solid: "[0, 0, 850, 1850, 0, 0, 1400, 0, 0]",
    half: [850, 1_850],
    turn: Some(4_500),
    speed: 9_000,
};

/// A car near the one end of [`ROADS`], and a bicycle at the other.
const ROAD_CAR: Thing = Thing {
    name: "road-car",
    ..CAR
};
const ROAD_BICYCLE: Thing = Thing {
    name: "road-bicycle",
    at: [180_000, -125_000],
    yaw: 270_000,
    ..BICYCLE
};

/// The first car and the first bicycle in a world with [`HUTS`].
const HUT_CAR: Thing = Thing {
    name: "hut-car",
    ..CAR
};
const HUT_BICYCLE: Thing = Thing {
    name: "hut-bicycle",
    ..BICYCLE
};

/// #11936: sheds of the library in a world with a [`SHED_BICYCLE`], nearest to it first; the third stands in the pen that
/// has no gate, the last is a second one at the first one's spot.
const SHEDS: [(&str, [i64; 2]); 5] = [
    ("shed-near", [40_000, -20_000]),
    ("shed-far", [70_000, -50_000]),
    ("shed-in-the-pen", [-20_000, -64_000]),
    ("shed-farthest", [25_000, -80_000]),
    ("shed-near-again", [40_000, -20_000]),
];
const SHED_BICYCLE: Thing = Thing {
    name: "shed-bicycle",
    ..BICYCLE
};

/// Two cars, one before each end of [`STREET`], their fronts to it, each far enough off for the other to drive past it.
const STREET_CARS: [Thing; 2] = [
    Thing {
        name: "car-south",
        at: [100_000, -235_000],
        ..CAR
    },
    Thing {
        name: "car-north",
        at: [100_000, -125_000],
        yaw: 180_000,
        ..CAR
    },
];

/// No road vehicle: a sofa on castors for three, of the test's own library ([`SOFA_ENTRY`]).
const SOFA: Thing = Thing {
    name: "sofa",
    kind: "core-castor_sofa",
    at: START,
    yaw: 0,
    solid: "[0, 0, 1000, 450, 0, 0, 900, 0, 0]",
    half: [1_000, 450],
    turn: None,
    speed: 1_500,
};

const SOFA_ENTRY: &str = r#"{
  "format": "souls-entry/1", "kind": "eden:castor_sofa", "owner": "thing", "state": {},
  "points": {
    "left_foot": {"role": "stand", "at_mm": [660, 0, 800], "yaw_mdeg": 180000},
    "middle_foot": {"role": "stand", "at_mm": [0, 0, 800], "yaw_mdeg": 180000},
    "right_foot": {"role": "stand", "at_mm": [-660, 0, 800], "yaw_mdeg": 180000},
    "arm": {"role": "contact", "at_mm": [940, 600, 200]}
  },
  "slots": {
    "left": {"admits": "body", "posture": "sit", "most": 1, "at_mm": [660, 450, 0], "stand": "left_foot"},
    "middle": {"admits": "body", "posture": "sit", "most": 1, "at_mm": [0, 450, 0], "stand": "middle_foot"},
    "right": {"admits": "body", "posture": "sit", "most": 1, "at_mm": [-660, 450, 0], "stand": "right_foot"}
  },
  "geometry": {"bounds_mm": [2000, 900, 900]},
  "forms": {
    "ride": {
      "who": "anyone", "starts": "act", "needs": [{"need": "slot_free", "slot": "left"}],
      "steps": [{"step": "walk_to", "point": "left"}, {"step": "sit", "slot": "left"}],
      "effects": [{"change": "reparent", "what": "actor", "into": "left", "event": "sat_down"}]
    },
    "steer": {
      "who": "holder", "starts": "act",
      "takes": {"toward": {"type": "thing", "select": {"of": "things", "in": "here", "anchor": "me", "order": "nearest", "rank": 1}}},
      "needs": [], "steps": [{"step": "move", "move": "steer", "at": "arm", "toward": {"arg": "toward"}}], "effects": []
    }
  },
  "vehicle": {"drive": "left", "steer": "steer", "speed_mm_s": 1500, "ground": "level"},
  "motion": {"how": "fixed"}, "loose": {"ever": true},
  "text": {"card": "A sofa on castors.", "seat": "seat"},
  "card": {"text": "card", "category": "seat"}
}"#;

/// A rack frame that stands loose on the open ground, for two to carry.
const LOAD: (&str, [i64; 2]) = ("load", [28_000, -40_000]);

/// Whether the world of the thing so named has [`HUTS`].
fn by_huts(name: &str) -> bool {
    name.starts_with("hut-")
}

fn world(driven: &[Thing]) -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let by_sheds = driven[0].name == SHED_BICYCLE.name;
    let on_ground = |id: &str, kind: &str, ([x, z], yaw): ([i64; 2], i64), solids: &str| {
        json::parse(&format!(
            r#"{{"id": "{id}", "def": "{kind}@1", "ref": "{kind}@1", "parent": null,
                "pose": [{x}, 0, {z}, {yaw}], "world": [{x}, 0, {z}, {yaw}], "scale_ppm": 1000000, "name": "{id}",
                "solids": [{solids}]}}"#
        ))
        .unwrap()
    };
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => {
                let mut kinds: BTreeSet<&str> = driven.iter().map(|d| d.kind).collect();
                kinds.extend(by_sheds.then_some("core-shed"));
                for kind in kinds {
                    let hash = replica::ids::sha256(format!("souls/testworld/{kind}@1").as_bytes());
                    let hash = replica::encode::to_hex(&hash);
                    let name = kind.replacen('-', ":", 1).replace('-', "_");
                    let kind = format!(
                        r#"{{"ref": "{kind}@1", "hash": "{hash}", "name": "{name}", "form": "point"}}"#
                    );
                    a.push(json::parse(&kind).unwrap());
                }
            }
            ("things", Json::Arr(a)) => {
                for d in driven {
                    a.push(on_ground(d.name, d.kind, (d.at, d.yaw), d.solid));
                }
                a.push(on_ground(LOAD.0, "testworld-rack-upright", (LOAD.1, 0), ""));
                for (id, at) in SHEDS.into_iter().filter(|_| by_sheds) {
                    let solid = "[0, 0, 1500, 1300, 0, 0, 2500, 5, 0]";
                    a.push(on_ground(id, "core-shed", (at, 0), solid));
                }
                let alone = driven.iter().map(|d| d.name).eq([CAR.name]);
                let roads = driven.iter().any(|d| d.name == ROAD_CAR.name);
                let far = FAR_OUT.into_iter().filter(|_| alone || roads);
                for (id, [[ax, az], [bx, bz]]) in ROADS.into_iter().filter(|_| roads) {
                    a.push(
                        json::parse(&format!(
                            r#"{{"id": "{id}", "def": "testworld-box@1", "ref": "testworld-box@1", "parent": null,
                                "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "{id}",
                                "worldShape": true, "shape": {{"path": [[{ax}, {az}], [{bx}, {bz}]],
                                "width": {ROAD_WIDE}, "road": [2]}}}}"#
                        ))
                        .unwrap(),
                    );
                }
                let street = driven.iter().any(|d| d.name == STREET_CARS[0].name);
                let street = STREET.into_iter().filter(|_| street);
                let huts = HUTS.into_iter().filter(|_| by_huts(driven[0].name));
                let yard = driven.iter().any(|d| d.name == in_time::YARD_CAR.name);
                let yard = YARD.into_iter().filter(|_| yard);
                let boxes = BOXES.into_iter().chain(far).chain(street).chain(huts);
                if driven.iter().any(|d| d.name == in_time::YARD_CAR.name) {
                    for (k, at) in in_time::posts().enumerate() {
                        let solid = "[0, 0, 100, 100, 0, 0, 1000, 5, 0]";
                        a.push(on_ground(
                            &format!("yard-post-{k}"),
                            "testworld-box",
                            (at, 0),
                            solid,
                        ));
                    }
                }
                for (id, at, half) in boxes.chain(yard) {
                    let solid = format!("[0, 0, {}, {}, 0, 0, 2000, 5, 0]", half[0], half[1]);
                    a.push(on_ground(id, "testworld-box", (at, 0), &solid));
                }
            }
            _ => {}
        }
    }
    f.to_json()
}

/// A point on the open ground, mm, as a steer's argument.
fn there([x, z]: [i64; 2]) -> BTreeMap<u64, Value> {
    BTreeMap::from([(1, Value::Array(vec![int(x * 1_000), int(z * 1_000)]))])
}

/// The same as a walk's.
fn on_foot([x, z]: [i64; 2]) -> BTreeMap<u64, Value> {
    BTreeMap::from([(
        1,
        Value::Array(vec![int(x * 1_000), int(0), int(z * 1_000)]),
    )])
}

/// A world of [`world`] seeded in its own folder, and what it holds.
struct Place {
    dir: PathBuf,
    im: import_eden::Import,
    driven: Vec<Thing>,
    /// The first of them.
    thing: Id,
    ground: Id,
}

impl Place {
    fn new(name: &str) -> Place {
        Place::with(name, &[BICYCLE])
    }

    fn with(name: &str, driven: &[Thing]) -> Place {
        let text = world(driven);
        let im = import_eden::load(&text).expect("the world loads");
        let base = std::env::var_os("DRIVEN_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let tmp = base.join(format!("driven-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let facts = tmp.join("facts.json");
        std::fs::write(&facts, text).unwrap();
        let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let entries = tmp.join("entries");
        for f in walk(&library) {
            let to = entries.join(f.strip_prefix(&library).unwrap());
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(&f, to).unwrap();
        }
        std::fs::write(entries.join("castor_sofa.json"), SOFA_ENTRY).unwrap();
        let dir = tmp.join("w");
        let seeded = Command::new(env!("CARGO_BIN_EXE_worldd"))
            .args(["seed", "--facts"])
            .arg(&facts)
            .arg("--dir")
            .arg(&dir)
            .arg("--entries")
            .arg(&entries)
            .args(["--souls", "0", "--at", "0,26"])
            .output()
            .unwrap();
        assert!(
            seeded.status.success(),
            "seed: {}",
            String::from_utf8_lossy(&seeded.stderr)
        );
        let (thing, ground) = (im.nodes[driven[0].name], im.nodes["ground"]);
        Place {
            dir,
            im,
            driven: driven.to_vec(),
            thing,
            ground,
        }
    }

    /// Soul `n`, born in the world, and its body.
    fn join(&self, n: u64) -> (Client, Id) {
        let mut c = connect(&self.dir, n, 0, self.im.nodes["world"].scope());
        c.act(JOIN, None, BTreeMap::new())
            .expect("born by the entry");
        let mut last = None;
        for p in parts(&self.dir) {
            for e in p.effects {
                let Body::Changes(cs) = e.body else { continue };
                for c in cs {
                    if let Change::Create { node, kind, .. } = c.change
                        && kind.as_str().contains("body")
                    {
                        last = Some(node);
                    }
                }
            }
        }
        (c, last.expect("a body in the log"))
    }

    /// The first driven thing over its whole life so far, as the log has it.
    fn ride(&self) -> Ride {
        self.ride_of(0)
    }

    fn ride_of(&self, k: usize) -> Ride {
        let thing = self.driven[k];
        Ride::read(&self.dir, self.im.nodes[thing.name], thing)
    }

    /// Waits until the first driven thing stands on no course, at most `most`; the ride then.
    fn stands(&self, most: Duration) -> Ride {
        self.stands_of(0, most)
    }

    fn stands_of(&self, k: usize, most: Duration) -> Ride {
        let from = Instant::now();
        loop {
            let ride = self.ride_of(k);
            if ride.stands() {
                return ride;
            }
            assert!(
                from.elapsed() < most,
                "still on its way after {most:?}: {:?}",
                ride.now()
            );
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// The rows of `body`, those in a driven thing's seat where that thing was put last.
    fn on_foot(&self, body: Id) -> Vec<Row> {
        let things: Vec<Id> = self.driven.iter().map(|d| self.im.nodes[d.name]).collect();
        rows(&self.dir, &self.im.tree, &things, body)
    }

    fn end(self) {
        let _ = std::fs::remove_dir_all(self.dir.parent().unwrap());
    }
}

/// Every file under `dir`.
fn walk(dir: &Path) -> impl Iterator<Item = PathBuf> {
    let mut left = vec![dir.to_path_buf()];
    std::iter::from_fn(move || {
        while let Some(p) = left.pop() {
            if !p.is_dir() {
                return Some(p);
            }
            left.extend(std::fs::read_dir(p).unwrap().map(|f| f.unwrap().path()));
        }
        None
    })
}

/// Where a thing is over time, by the log.
struct Ride {
    make: Make,
    /// From when on: where it is put and how it is turned, and the course it is on.
    legs: Vec<(Micros, Vec3, i64, Option<Table>)>,
    /// What it said of its driver and its waits, each from when on.
    said: Vec<(Micros, Option<Does>)>,
    /// Its F_STEER as it is now.
    steer: Value,
    /// The world time of the log's first tick with an effect, and that tick.
    clock: (u64, Micros),
    /// The boxes in its world.
    boxes: Vec<(&'static str, [i64; 2], [i64; 2])>,
}

/// What moves as `of`, of its whole size and with nowhere to step off.
fn make(of: Thing) -> Make {
    let [x, z] = of.half.map(|v| v * 1_000);
    let size = Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: 0,
        loose: false,
        lying: false,
    };
    let turn = of.turn.map(|t| t * 1_000);
    Make::new(&[size], Vec::new(), turn, of.speed * 1_000).unwrap()
}

impl Ride {
    fn read(dir: &Path, thing: Id, of: Thing) -> Ride {
        let street = STREET_CARS.iter().any(|c| c.name == of.name);
        let street = STREET.into_iter().filter(|_| street);
        let huts = HUTS.into_iter().filter(|_| by_huts(of.name));
        let mut ride = Ride {
            boxes: BOXES.into_iter().chain(street).chain(huts).collect(),
            make: make(of),
            legs: Vec::new(),
            said: Vec::new(),
            steer: Value::Map(BTreeMap::new()),
            clock: (0, 0),
        };
        for p in parts(dir) {
            let tick = match p.rest.get(&answers::TICK) {
                Some(Value::Uint(t)) => Some(*t),
                _ => None,
            };
            for e in p.effects {
                let at = e.envelope.at;
                if ride.clock.1 == 0
                    && let Some(t) = tick.filter(|_| at > 0)
                {
                    ride.clock = (t, at);
                }
                match e.body {
                    Body::Changes(cs) => {
                        for c in cs {
                            match c.change {
                                Change::Create { node, pose, .. } if node == thing => {
                                    ride.legs.push((at, pose.position, of.yaw, None));
                                }
                                Change::Set {
                                    node, field, to, ..
                                } if node == thing && field == F_COURSE => {
                                    let (_, placed, yaw, _) = *ride.legs.last().unwrap();
                                    let table = Course::read(&to).map(|c| c.load().unwrap());
                                    ride.legs.push((at, placed, yaw, table));
                                }
                                Change::Set {
                                    node, field, to, ..
                                } if node == thing && field == F_STEER => {
                                    ride.steer = to.clone();
                                    let order = order_of(&BTreeMap::from([(field, to)]));
                                    ride.said.push((at, order.map(|o| o.does)));
                                }
                                _ => {}
                            }
                        }
                    }
                    Body::Transfer(TransferRec::Leave { node, pose, .. }) if node == thing => {
                        let front = pose.orientation.rotate(Vec3::new(1 << 20, 0, 0)).unwrap();
                        let yaw = sim::activity::places::yaw_of(front.x, front.z).unwrap();
                        ride.legs.push((at, pose.position, yaw, None));
                    }
                    _ => {}
                }
            }
        }
        ride
    }

    fn stands(&self) -> bool {
        self.legs.last().is_some_and(|l| l.3.is_none())
    }

    /// Whether it says that it was put down short of where it was steered.
    fn short(&self) -> bool {
        matches!(&self.steer, Value::Map(m) if m.get(&6) == Some(&Value::Uint(3)))
    }

    /// Where it is at world time `t`.
    fn at(&self, t: Micros) -> Pose {
        let leg = self.legs.iter().rev().find(|l| l.0 <= t);
        let (_, placed, yaw, table) = leg.unwrap_or(&self.legs[0]);
        match table {
            Some(table) => pose_of(table, *yaw, table.phase(t).unwrap().0),
            None => Pose {
                at: [placed.x, placed.z],
                yaw: *yaw,
            },
        }
    }

    fn now(&self) -> Pose {
        self.at(answers::now())
    }

    /// The world time of tick `n`.
    fn time(&self, n: u64) -> Micros {
        self.clock.1 + (n as i64 - self.clock.0 as i64) * 50_000
    }

    /// Every tick of its way from its first course to where it stands: how far it went, µm, and how near it came to the
    /// other Soul's `rows`, µm; asserted on the way: no tick farther than its speed, none in a box.
    fn check(&self, other: &[Row]) -> (i64, i64) {
        let first = self.legs.iter().find(|l| l.3.is_some());
        let (from, to) = (
            first.expect("it went").0,
            self.legs.last().unwrap().0 + 200_000,
        );
        let mut on = other.iter().map(|r| (self.time(r.tick), r.at)).peekable();
        let (mut gone, mut near, mut beside) = (0, i64::MAX, None);
        let mut was = self.at(from);
        let mut t = from;
        while t <= to {
            let now = self.at(t);
            let step = {
                let d = [now.at[0] - was.at[0], now.at[1] - was.at[1]];
                ((i128::from(d[0]).pow(2) + i128::from(d[1]).pow(2)).isqrt()) as i64
            };
            assert!(
                step <= self.make.speed / 20 + 5_000,
                "{:.3} m in one tick, from {was:?} to {now:?}",
                step as f64 / 1e6
            );
            gone += step;
            let here = Swept::standing(&self.make, now);
            for &(name, at, half) in &self.boxes {
                // Each box's edge, a point every 50 mm.
                let [w, d] = half;
                for k in (-w..=w).step_by(50) {
                    for p in [[k, -d], [k, d]] {
                        let q = [(at[0] + p[0]) * 1_000, (at[1] + p[1]) * 1_000];
                        assert!(
                            here.nearer(q, 1_000).is_none(),
                            "in {name} at {now:?}, {} s into its ride",
                            (t - from) / 1_000_000
                        );
                    }
                }
                for k in (-d..=d).step_by(50) {
                    for p in [[-w, k], [w, k]] {
                        let q = [(at[0] + p[0]) * 1_000, (at[1] + p[1]) * 1_000];
                        assert!(here.nearer(q, 1_000).is_none(), "in {name} at {now:?}");
                    }
                }
            }
            while let Some(r) = on.next_if(|r| r.0 <= t) {
                beside = Some(r.1);
            }
            if let Some(q) = beside
                && let Some(d) = here.nearer([q.x, q.z], 10_000_000)
            {
                near = near.min(d);
            }
            was = now;
            t += 50_000;
        }
        (gone, near)
    }
}

/// Whether two points on the ground are within `mm` of each other.
fn beside(a: [i64; 2], b: [i64; 2], mm: i64) -> bool {
    let [x, z] = [a[0] - b[0], a[1] - b[1]];
    i128::from(x).pow(2) + i128::from(z).pow(2) <= i128::from(mm * 1_000).pow(2)
}

fn last_at(rows: &[Row]) -> [i64; 2] {
    let r = rows.last().expect("a row");
    assert!(r.seat.is_none(), "on its own feet");
    [r.at.x, r.at.z]
}

/// The bicycle's 300 m: from the square south, round a wall 60 m long, to a place 300 m away. A Soul steps in its way on
/// the first stretch and stays there: it brakes, waits, and goes round. Then it stands where it was steered to, its
/// rider gets off beside it, and it stays there.
#[test]
fn a_bicycle_goes_300_m_round_a_wall_and_round_whoever_steps_in_its_way() {
    let place = Place::new("300-m");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    let (mut b, other) = place.join(2);
    let near = [8_000, -14_000];
    b.done("eden:walk", place.ground, on_foot(near));
    a.form("ride", place.thing);
    let to = [20_000, START[1] - 300_000];
    // A passenger's word is no driver's, and who is not in the saddle steers nothing.
    let not = b.act("carrier:steer", Some(place.thing), there(to));
    assert!(not.is_err_and(|e| e.starts_with("not-aboard")));
    a.done("carrier:steer", place.thing, there(to));
    // Into its way, where that passes nearest, 6 to 20 s on, and it stays there.
    let (way, now) = (place.ride(), answers::now());
    let ahead = (120..400).map(|k| way.at(now + k * 50_000).at.map(|v| v / 1_000));
    let off = |p: &[i64; 2]| (p[0] - near[0]).pow(2) + (p[1] - near[1]).pow(2);
    let on = ahead.min_by_key(off).unwrap();
    println!("the other Soul steps from {near:?} to {on:?} mm");
    assert!(off(&on) < 4_000_i64.pow(2), "its way passes by");
    b.done("eden:walk", place.ground, on_foot(on));
    // Nobody gets off while it goes.
    let off = a.act("eden:stand", Some(me), BTreeMap::new());
    assert!(off.is_err(), "a rise under way: {off:?}");
    let ride = place.stands(Duration::from_secs(180));
    let end = ride.now();
    println!("it stands at {end:?}");
    assert!(
        beside(end.at, [to[0] * 1_000, to[1] * 1_000], 300),
        "at the place it was steered to: {end:?}"
    );
    let (gone, nearest) = ride.check(&place.on_foot(other));
    println!(
        "{:.1} m; nearest to the other Soul {:.3} m",
        gone as f64 / 1e6,
        nearest as f64 / 1e6
    );
    assert!(gone > 300_000_000, "300 m and the way round the wall");
    let waits: Vec<_> = (ride.said.iter())
        .filter_map(|(at, does)| match does {
            Some(Does::Waits {
                on, until, since, ..
            }) => Some((*at, *on, until - since)),
            _ => None,
        })
        .collect();
    println!("it said it waits: {waits:?}");
    assert!(
        waits.iter().any(|w| w.1 == Some(other) && w.2 <= 4_000_000),
        "it says for whom it waits and for how long at most"
    );
    // The other Soul stood in its way all along: it went round, no nearer than that Soul is wide.
    assert!(
        (280_000..2_000_000).contains(&nearest),
        "{nearest} µm from the other Soul"
    );
    a.form("stand", me);
    let rows = place.on_foot(me);
    assert!(beside(last_at(&rows), end.at, 1_500), "off beside it");
    // Nothing is left where it stood before: the other Soul walks there and stands on that very spot.
    b.done("eden:walk", place.ground, on_foot(START));
    let rows = place.on_foot(other);
    let start = START.map(|v| v * 1_000);
    assert!(beside(last_at(&rows), start, 300), "where it had stood");
    assert_eq!(place.ride().now(), end, "it stays there");
    drop(served);
    place.end();
}

/// #11276: the steer its entry names drives it: the car comes to stand by the thing named. A passenger's is refused by
/// its own words, and one that names nothing where nothing is near is told so; neither moves it.
#[test]
fn i11276_the_steer_a_car_s_entry_names_drives_it_to_the_thing_named() {
    let place = Place::with("steered-by-its-form", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    let (mut b, _) = place.join(2);
    a.form("ride", place.thing);
    b.form("board", place.thing);
    let toward = |thing: Id| {
        let arg = Value::Array(vec![Value::Bytes(b"toward".to_vec()), thing.to_value()]);
        BTreeMap::from([(1, Value::Array(vec![arg]))])
    };
    let load = toward(place.im.nodes[LOAD.0]);
    let not = b.act("eden:steer", Some(place.thing), load.clone());
    assert!(
        not.is_err_and(|e| e.starts_with("not-permitted: who may: whoever sits in its driver"))
    );
    let nowhere = a.act("eden:steer", Some(place.thing), BTreeMap::new());
    let why = nowhere.expect_err("nothing is near");
    assert!(
        why.starts_with("steer-needs-a-point: toward")
            && why.contains("no place to drive to was found about"),
        "{why}"
    );
    let start = START.map(|v| v * 1_000);
    assert!(beside(place.ride().now().at, start, 10), "it stands");
    let load_again = load.clone();
    a.done("eden:steer", place.thing, load);
    // Accepted is under way: it is on a course, not only its driver's hands at the wheel.
    until(&place, Duration::from_secs(20), |r| !r.stands());
    // Steered once more on its way: its driver sits in it, so nobody waits for it to be back at a stop.
    a.done("eden:steer", place.thing, load_again.clone());
    let ride = place.stands(Duration::from_secs(120));
    ride.check(&[]);
    let end = ride.now().at;
    println!(
        "steered to the thing at {:?} mm it stands at {end:?}",
        LOAD.1
    );
    // Beside it, not on its spot: half its own length and a metre short of it, on the side it came from.
    let (load_at, half) = (LOAD.1.map(|v| v * 1_000), CAR.half[1] * 1_000);
    assert!(beside(end, load_at, 8_100), "{end:?}");
    assert!(!beside(end, load_at, CAR.half[1] + 900), "{end:?}");
    assert!(end[1] > load_at[1] + half, "{end:?}");
    // Steered to it once more it says that it stands there already, and does not creep nearer.
    let again = a.act("eden:steer", Some(place.thing), load_again);
    assert!(again.is_err_and(|e| e.starts_with("way-too-short: it stands there already")));
    // Named nothing with something near: it is not driven to whatever is nearest.
    let nearest = a.act("eden:steer", Some(place.thing), BTreeMap::new());
    assert!(nearest.is_err_and(|e| e.starts_with("steer-needs-a-point: toward")));
    drop(served);
    place.end();
}

/// #11936: a steer that names no place is told the places the bicycle can come to, nearest first, three at most: the one in
/// the pen, which is nearer than the last named, is left out, for the drive's own search finds no way to it. Asking moves
/// nothing. The first is reached by the act as it is told, and the one left out is refused.
#[test]
fn i11936_a_steer_that_names_no_place_is_told_where_the_bicycle_can_go() {
    let place = Place::with("where-to", &[SHED_BICYCLE]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    a.form("ride", place.thing);
    let show = replica::world_model::show;
    let shed = |k: usize| place.im.nodes[SHEDS[k].0];
    let asked = Instant::now();
    let why = a
        .act("eden:steer", Some(place.thing), BTreeMap::new())
        .expect_err("no place named");
    println!("answered after {:?}: {why}", asked.elapsed());
    assert!(
        why.starts_with(
            "steer-needs-a-point: toward: the thing to steer to; from here it can go to "
        ),
        "{why}"
    );
    let at = |k: usize| why.find(&show(shed(k)));
    let near = if at(0).is_some() { 0 } else { 4 };
    assert!(
        at(near).is_some() && at(near) < at(1) && at(1) < at(3),
        "{why}"
    );
    assert!(at(0).is_none() || at(4).is_none(), "one spot, once: {why}");
    assert!(at(2).is_none(), "the pen has no gate: {why}");
    let (it, first) = (show(place.thing), show(shed(near)));
    assert!(
        why.ends_with(&format!("; next: steer on {it} with toward {first}")),
        "{why}"
    );
    assert!(place.ride().legs.iter().all(|l| l.3.is_none()), "unmoved");
    let toward = |thing: Id| {
        let arg = Value::Array(vec![Value::Bytes(b"toward".to_vec()), thing.to_value()]);
        BTreeMap::from([(1, Value::Array(vec![arg]))])
    };
    let pen = a.act("eden:steer", Some(place.thing), toward(shed(2)));
    println!("into the pen: {pen:?}");
    assert!(pen.is_err(), "no way into the pen");
    a.done("eden:steer", place.thing, toward(shed(near)));
    let ride = place.stands(Duration::from_secs(120));
    let end = ride.now().at;
    println!(
        "steered to the shed at {:?} mm it stands at {end:?}",
        SHEDS[0].1
    );
    assert!(
        beside(end, SHEDS[0].1.map(|v| v * 1_000), 11_000),
        "{end:?}"
    );
    drop(served);
    place.end();
}

/// The place a refused steer names, mm.
fn named(why: &str) -> [i64; 2] {
    let near = why.split("can come to (").nth(1).expect("a place");
    let near = near.split(')').next().unwrap().split(", ");
    let near: Vec<f64> = near.map(|n| n.parse().unwrap()).collect();
    [0, 1].map(|k| (near[k] * 1_000.0).round() as i64)
}

/// A point 1.1 m before a wall, where a car has room in no heading: it is refused as that, not once every way there was
/// tried, and a steer to the place it names is taken.
#[test]
fn a_car_steered_close_before_a_wall_is_told_where_it_has_room() {
    let place = Place::with("no-room", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    a.form("ride", place.thing);
    let why = a
        .act("carrier:steer", Some(place.thing), there([25_000, -98_700]))
        .expect_err("no room there");
    assert!(why.starts_with("no-way-for-its-size"), "{why}");
    assert!(why.contains("has no room at (25.0, -98.7) m"), "{why}");
    let near = named(&why);
    a.done("carrier:steer", place.thing, there(near));
    let ride = place.stands(Duration::from_secs(90));
    ride.check(&[]);
    let end = ride.now().at;
    assert!(
        beside(end, near.map(|v| v * 1_000), 300),
        "{end:?} {near:?}"
    );
    drop(served);
    place.end();
}

/// No way that fits: into a pen with no gate. Refused by name before anything moves, with about the nearest place it can
/// come to; a steer there is taken.
#[test]
fn a_place_it_cannot_come_to_is_refused_with_the_nearest_it_can() {
    let place = Place::new("no-way");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    a.form("ride", place.thing);
    let why = a
        .act(
            "carrier:steer",
            Some(place.thing),
            there([-20_000, -64_000]),
        )
        .expect_err("no way into the pen");
    assert!(why.starts_with("no-way-for-its-size"), "{why}");
    assert!(why.contains("it needs a way 1."), "{why}");
    assert!(place.ride().legs.iter().all(|l| l.3.is_none()), "unmoved");
    let near = named(&why);
    a.done("carrier:steer", place.thing, there(near));
    let ride = place.stands(Duration::from_secs(90));
    ride.check(&[]);
    assert!(
        beside(ride.now().at, near.map(|v| v * 1_000), 300),
        "{:?} for {near:?}",
        ride.now()
    );
    a.form("stand", me);
    drop(served);
    place.end();
}

/// Told to stop in an alley 2.2 m wide, with a Soul that stepped in front of it: it stands, and its rider gets off there.
/// The Soul has walked past the bicycle where it stood before, its rider still in the saddle.
#[test]
fn stopped_in_a_narrow_alley_with_somebody_in_front_its_rider_gets_off() {
    let place = Place::new("alley");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    let (mut b, other) = place.join(2);
    a.form("ride", place.thing);
    // While it stands, too, a stop holds against the steer before it, and of two steers the later: the first is for the
    // pen, whose search is long, and is answered as soon as it is overtaken.
    let pen = there([-20_000, -64_000]);
    let asked = Instant::now();
    a.send("carrier:steer", Some(place.thing), pen.clone());
    a.send("carrier:stop", Some(place.thing), BTreeMap::new());
    a.send("carrier:steer", Some(place.thing), pen);
    a.send("carrier:steer", Some(place.thing), there([0, -40_000]));
    let mut said = [(); 4].map(|()| a.answer("steer, stop, steer, steer"));
    said.sort();
    let names = said.map(|r| {
        r.map_or_else(
            |e| e.split(':').next().unwrap().to_owned(),
            |()| "ok".into(),
        )
    });
    assert_eq!(
        names,
        ["ok", "not-moving", "steer-overtaken", "steer-overtaken"]
    );
    println!("the later steer answered after {:?}", asked.elapsed());
    let ride = place.stands(Duration::from_secs(60));
    assert!(
        beside(ride.now().at, [0, -40_000_000], 300),
        "{:?}",
        ride.now()
    );
    b.done("eden:walk", place.ground, on_foot([-1_600, -56_500]));
    a.done("carrier:steer", place.thing, there([0, -70_000]));
    b.done("eden:walk", place.ground, on_foot([0, -54_000]));
    std::thread::sleep(Duration::from_millis(2_500));
    // Steered back at the last moment and then told to stop: the stop holds, whenever the other way is found.
    a.send("carrier:steer", Some(place.thing), there([0, -40_000]));
    a.send("carrier:stop", Some(place.thing), BTreeMap::new());
    let mut said = [a.answer("a steer or a stop"), a.answer("a steer or a stop")];
    said.sort();
    assert_eq!(said[0], Ok(()), "the stop");
    let over = said[1].as_ref().expect_err("the steer");
    assert!(over.starts_with("steer-overtaken"), "{over}");
    let ride = place.stands(Duration::from_secs(20));
    ride.check(&place.on_foot(other));
    let end = ride.now();
    println!("it stands at {end:?}");
    assert!(
        end.at[0].abs() < 600_000 && end.at[1] < -44_000_000 && end.at[1] > -53_500_000,
        "in the alley: {end:?}"
    );
    a.form("stand", me);
    let rows = place.on_foot(me);
    assert!(beside(last_at(&rows), end.at, 1_500), "off beside it");
    drop(served);
    place.end();
}

/// Somebody asks to get off again and again as the bicycle comes to a stand, several times in each tick: refused until it
/// stands there with its places, then taken once, and each time they step off beside it.
#[test]
fn whoever_asks_to_get_off_all_the_while_steps_off_where_it_stands() {
    let place = Place::new("asks-off");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    let mut off = Vec::new();
    for k in 0..4 {
        a.form("ride", place.thing);
        let to = [START, [START[0], START[1] - 20_000]][(k + 1) % 2];
        a.done("carrier:steer", place.thing, there(to));
        let at = to.map(|v| v * 1_000);
        let from = Instant::now();
        while !beside(place.ride().now().at, at, 2_500) {
            assert!(from.elapsed() < Duration::from_secs(30), "it goes there");
        }
        let asks = 250;
        for _ in 0..asks {
            a.send("eden:stand", Some(me), BTreeMap::new());
            std::thread::sleep(Duration::from_millis(15));
        }
        let taken = (0..asks).filter(|_| a.answer("eden:stand").is_ok());
        assert!(taken.count() > 0, "SETUP: it stood before the asking ended");
        let (end, on) = (
            place.stands(Duration::from_secs(1)).now().at,
            last_at(&place.on_foot(me)),
        );
        let [x, z] = [on[0] - end[0], on[1] - end[1]];
        off.push(((x * x + z * z) as f64).sqrt() / 1e6);
        println!(
            "ride {k}: it stands at {end:?}, they stepped off {:.2} m from there",
            off[k]
        );
    }
    assert!(
        off.iter().all(|m| *m < 1.5),
        "beside it each time: {off:.2?} m"
    );
    drop(served);
    place.end();
}

/// #11000: who rides goes far and takes no step. A Soul lies down beside the bicycle, gets on from where it lies and
/// rides: its record is as its own acts left it, all the way. Its own getting off ends it, not the world.
#[test]
fn a_ride_is_no_step_of_its_riders() {
    /// A body's posture in the library's entry.
    const POSTURE: u64 = 28;
    let place = Place::new("no-step");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    let told = || {
        let mut out = Vec::new();
        for e in parts(&place.dir).into_iter().flat_map(|p| p.effects) {
            let by = matches!(e.envelope.cause, Cause::World);
            let Body::Changes(cs) = e.body else { continue };
            out.extend(cs.into_iter().filter_map(|c| match c.change {
                Change::Set {
                    node,
                    field: POSTURE,
                    to: Value::Text(t),
                    ..
                } if node == me => Some((t.as_str().to_owned(), by)),
                _ => None,
            }));
        }
        out
    };
    // On and off once: it stands where one gets on.
    a.form("ride", place.thing);
    a.form("stand", me);
    let spot = Value::Array(vec![Value::Bytes(b"spot".to_vec()), place.thing.to_value()]);
    let spot = BTreeMap::from([(1, Value::Array(vec![spot]))]);
    a.done("eden:lie_down", me, spot);
    let lies = told();
    println!("lies beside it: {lies:?}");
    assert!(
        lies.last()
            .is_some_and(|(t, by)| t.ends_with(":lie") && !by)
    );
    a.form("ride", place.thing);
    a.done("carrier:steer", place.thing, there([20_000, -20_000]));
    let ride = place.stands(Duration::from_secs(60));
    assert!(ride.check(&[]).0 > 40_000_000, "it went far");
    assert_eq!(told(), lies, "nothing of its posture written on the way");
    a.form("stand", me);
    let last = told();
    println!("gets off: {last:?}");
    let own = |(t, by): &(String, bool)| t.ends_with(":stand") && !by;
    assert!(last.len() == lies.len() + 1 && last.last().is_some_and(own));
    drop(served);
    place.end();
}

/// The world is killed in mid-ride and served again: the bicycle and its rider are where the course has them, go on to
/// the place, and the rider gets off there. So from its log alone, and from a checkpoint taken under way. Another Soul
/// that walks straight at it then goes round it: what stands there is in its way.
#[test]
fn a_ride_goes_on_after_a_restart() {
    goes_on("restart", &[], |_| {
        std::thread::sleep(Duration::from_secs(6))
    });
}

#[test]
fn a_ride_goes_on_from_a_checkpoint_taken_under_way() {
    goes_on("checkpoint", &["--checkpoint-every", "1"], |place| {
        let from = Instant::now();
        loop {
            let r = sim::checkpoint::restore(&place.dir.join("checkpoints")).unwrap();
            let order = r.and_then(|r| {
                let n = r.tree.node(r.tree.handle(place.thing)?)?;
                order_of(n.fields())
            });
            if order.is_some() {
                break;
            }
            let ride = place.ride();
            assert!(
                from.elapsed() < Duration::from_secs(15) && !ride.stands(),
                "no checkpoint has it under way: {:?}",
                ride.now()
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

fn goes_on(name: &str, args: &[&str], under_way: impl Fn(&Place)) {
    let place = Place::new(name);
    let served = serve_with(&place.dir, args);
    let (mut a, me) = place.join(1);
    a.form("ride", place.thing);
    let to = [20_000, -60_000];
    a.done("carrier:steer", place.thing, there(to));
    under_way(&place);
    let before = place.ride();
    let at = before.now();
    assert!(!before.stands(), "under way at {at:?}");
    let (seq, lineage) = (a.2, a.3);
    drop(a);
    drop(served);
    let served = serve(&place.dir);
    let mut a = connect(&place.dir, 1, seq, lineage);
    let (mut b, other) = place.join(2);
    let [west, east] = [-3_000, 3_000].map(|x| on_foot([to[0] + x, to[1]]));
    b.send("eden:walk", Some(place.ground), west);
    let ride = place.stands(Duration::from_secs(90));
    ride.check(&[]);
    let end = ride.now();
    println!("under way at {at:?}; after the restart it stands at {end:?}");
    assert!(
        beside(end.at, [to[0] * 1_000, to[1] * 1_000], 300),
        "at the place it was steered to: {end:?}"
    );
    a.form("stand", me);
    let rows = place.on_foot(me);
    assert!(beside(last_at(&rows), end.at, 1_500), "off beside it");
    let on = rows.iter().rposition(|r| r.seat == Some(place.thing));
    let off = &rows[on.expect("it rode")..];
    assert!(
        jumps(off).0.is_empty(),
        "no jump off it: {:?}",
        jumps(off).0
    );
    assert!(flat(off[0].at, off[off.len() - 1].at) < 1_500_000);
    // The other Soul, from one side of it to the other.
    assert_eq!(b.answer("eden:walk"), Ok(()));
    let first = place.on_foot(other).len();
    b.done("eden:walk", place.ground, east);
    let rows = place.on_foot(other);
    let last = last_at(&rows);
    assert!(beside(
        last,
        [to[0] * 1_000 + 3_000_000, to[1] * 1_000],
        300
    ));
    // Its own box, narrower than all of it: what a walker keeps clear of.
    let its = Thing {
        half: [100, 850],
        ..BICYCLE
    };
    let its = Swept::standing(&make(its), end);
    let near = (rows[first..].iter())
        .filter_map(|r| its.nearer([r.at.x, r.at.z], 10_000_000))
        .min();
    println!("the other Soul came {near:?} um from it");
    let round = 270_000..1_500_000;
    assert!(
        near.is_some_and(|n| round.contains(&n)),
        "round it, not through it: {near:?}"
    );
    drop(served);
    place.end();
}

/// A car's kilometre with four in it: from the square south, east, and back north. One stops it where they like and
/// gets out; the second gets out at the end of the next stretch, the driver and the fourth at the last. Nobody gets out while it goes,
/// and each stands beside it afterwards, with no jump.
#[test]
fn a_car_drives_a_kilometre_and_each_of_its_four_riders_gets_out_where_they_like() {
    let place = Place::with("car", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, driver) = place.join(1);
    let (mut b, second) = place.join(2);
    let (mut c, third) = place.join(3);
    let (mut d, fourth) = place.join(4);
    a.form("ride", place.thing);
    b.form("board", place.thing);
    c.form("board", place.thing);
    d.form("board", place.thing);
    let out = |who: &mut Client, body: Id, ride: &Ride| {
        who.form("stand", body);
        let rows = place.on_foot(body);
        let end = ride.now();
        assert!(
            beside(last_at(&rows), end.at, 2_500),
            "out beside it: {end:?}"
        );
        let on = rows.iter().rposition(|r| r.seat == Some(place.thing));
        let off = &rows[on.expect("in it")..];
        assert!(
            jumps(off).0.is_empty(),
            "no jump out of it: {:?}",
            jumps(off).0
        );
    };
    let to = [[20_000, -330_000], [330_000, -330_000], [330_000, 200_000]];
    // The passenger is no driver, whatever they ask.
    let not = b.act("carrier:steer", Some(place.thing), there(to[0]));
    assert!(not.is_err_and(|e| e.starts_with("not-its-driver")));
    a.done("carrier:steer", place.thing, there(to[0]));
    std::thread::sleep(Duration::from_secs(14));
    let under_way = b.act("eden:stand", Some(second), BTreeMap::new());
    assert!(under_way.is_err(), "nobody gets out of a car that goes");
    b.done("carrier:stop", place.thing, BTreeMap::new());
    let ride = place.stands(Duration::from_secs(20));
    assert!(
        !beside(ride.now().at, to[0].map(|v| v * 1_000), 20_000),
        "on the way"
    );
    out(&mut b, second, &ride);
    a.done("carrier:steer", place.thing, there(to[1]));
    let ride = place.stands(Duration::from_secs(180));
    assert!(
        beside(ride.now().at, to[1].map(|v| v * 1_000), 300),
        "{:?}",
        ride.now()
    );
    out(&mut c, third, &ride);
    a.done("carrier:steer", place.thing, there(to[2]));
    let ride = place.stands(Duration::from_secs(120));
    let end = ride.now();
    assert!(beside(end.at, to[2].map(|v| v * 1_000), 300), "{end:?}");
    let (gone, near) = ride.check(&place.on_foot(second));
    println!(
        "{:.1} m; {:.3} m from whom it left",
        gone as f64 / 1e6,
        near as f64 / 1e6
    );
    assert!(gone >= 1_000_000_000, "a kilometre: {gone} µm");
    out(&mut a, driver, &ride);
    out(&mut d, fourth, &ride);
    drop(served);
    place.end();
}

/// The world is killed with a driver and two passengers in a car on its way, and served again: it goes on to the place with
/// all three in their places. The driver gets out first; nobody else drives it from where they sit. One of the others gets
/// out, takes the wheel, and drives on with the third still in it.
#[test]
fn a_car_goes_on_with_all_in_it_after_a_restart_and_a_passenger_takes_the_wheel() {
    let place = Place::with("car-restart", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, driver) = place.join(1);
    let (mut b, second) = place.join(2);
    let (mut c, third) = place.join(3);
    a.form("ride", place.thing);
    b.form("board", place.thing);
    c.form("board", place.thing);
    let to = [[START[0], START[1] - 60_000], [START[0], START[1] - 90_000]];
    a.done("carrier:steer", place.thing, there(to[0]));
    std::thread::sleep(Duration::from_secs(4));
    assert!(!place.ride().stands(), "SETUP: under way");
    let was = [a, b, c].map(|who| (who.2, who.3));
    drop(served);
    let served = serve(&place.dir);
    let again = |k: usize| connect(&place.dir, k as u64 + 1, was[k].0, was[k].1);
    let (mut a, mut b) = (again(0), again(1));
    let in_it = |who: Id| {
        let rows = place.on_foot(who);
        assert_eq!(rows.last().and_then(|r| r.seat), Some(place.thing));
        rows
    };
    let ride = place.stands(Duration::from_secs(60));
    let end = ride.now();
    assert!(beside(end.at, to[0].map(|v| v * 1_000), 300), "{end:?}");
    ride.check(&[]);
    for who in [driver, second, third] {
        in_it(who);
    }
    a.form("stand", driver);
    let out = last_at(&place.on_foot(driver));
    assert!(beside(out, end.at, 2_500), "out beside it");
    let not = b.act("carrier:steer", Some(place.thing), there(to[1]));
    assert!(not.is_err_and(|e| e.starts_with("not-its-driver")));
    let aside = [to[0][0] + 6_000, to[0][1]];
    a.done("eden:walk", place.ground, on_foot(aside));
    b.form("stand", second);
    b.form("ride", place.thing);
    b.done("carrier:steer", place.thing, there(to[1]));
    let ride = place.stands(Duration::from_secs(60));
    let end = ride.now();
    assert!(beside(end.at, to[1].map(|v| v * 1_000), 300), "{end:?}");
    let (_, near) = ride.check(&place.on_foot(driver));
    println!("it went by {near} um from whom it left");
    for who in [second, third] {
        in_it(who);
    }
    drop(served);
    place.end();
}

/// The driver and a passenger ask to get out again and again as the car comes to a stand, and somebody who stands where
/// they got in asks to get in: both step off beside it where it stands, and nobody is put in it from afar.
#[test]
fn whoever_asks_all_the_while_gets_in_and_out_of_a_car_where_it_stands() {
    let place = Place::with("car-asks", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, driver) = place.join(1);
    let (mut b, second) = place.join(2);
    let (mut c, left) = place.join(3);
    a.form("ride", place.thing);
    b.form("board", place.thing);
    c.done(
        "eden:walk",
        place.ground,
        on_foot([START[0] + 2_500, START[1]]),
    );
    let to = [START[0], START[1] - 40_000];
    a.done("carrier:steer", place.thing, there(to));
    let from = Instant::now();
    while !beside(place.ride().now().at, to.map(|v| v * 1_000), 6_000) {
        assert!(from.elapsed() < Duration::from_secs(30), "it goes there");
    }
    const ASKS: usize = 250;
    for _ in 0..ASKS {
        a.send("eden:stand", Some(driver), BTreeMap::new());
        b.send("eden:stand", Some(second), BTreeMap::new());
        c.send("eden:board", Some(place.thing), BTreeMap::new());
        std::thread::sleep(Duration::from_millis(15));
    }
    let end = place.stands(Duration::from_secs(1)).now().at;
    for (who, body) in [(&mut a, driver), (&mut b, second)] {
        let taken = (0..ASKS).filter(|_| who.answer("eden:stand").is_ok());
        assert!(taken.count() > 0, "SETUP: it stood before the asking ended");
        let on = last_at(&place.on_foot(body));
        println!("it stands at {end:?}, one of them stepped off to {on:?}");
        assert!(beside(on, end, 2_500), "out beside it");
    }
    let taken = (0..ASKS).filter(|_| c.answer("eden:board").is_ok()).count();
    assert_eq!(taken, 1, "whoever was left behind gets in, once");
    let rows = place.on_foot(left);
    let got_in = rows.iter().position(|r| r.seat.is_some());
    let at = rows[got_in.expect("in it") - 1].at;
    println!("whoever was left behind got in from {at:?}");
    assert!(beside([at.x, at.z], end, 3_000), "in it from {at:?}");
    drop(served);
    place.end();
}

/// One who has asked to get into a car and still walks to it is waited for (#4932): the driver is told who it is, asks again
/// as a driver does, and the car sets off with both in it. One who is far off is not.
#[test]
fn a_car_waits_for_whoever_still_walks_to_it_to_get_in() {
    let place = Place::with("car-comers", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    let (mut b, second) = place.join(2);
    let (mut c, _) = place.join(3);
    a.form("ride", place.thing);
    for (who, off) in [(&mut b, 6_000), (&mut c, 30_000)] {
        who.done(
            "eden:walk",
            place.ground,
            on_foot([START[0] + off, START[1]]),
        );
    }
    c.send("eden:board", Some(place.thing), BTreeMap::new());
    b.send("eden:board", Some(place.thing), BTreeMap::new());
    std::thread::sleep(Duration::from_millis(1_000));
    let to = [START[0], START[1] - 40_000];
    let from = Instant::now();
    let mut told = Vec::new();
    while let Err(why) = a.act("carrier:steer", Some(place.thing), there(to)) {
        assert!(why.starts_with("somebody-getting-on"), "{why}");
        told.push(why);
        assert!(
            from.elapsed() < Duration::from_secs(12),
            "it waits no longer"
        );
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("told {} times, first: {:?}", told.len(), told.first());
    let first = told.first().expect("told who is not in yet");
    assert!(first.contains(&show(second)), "by whom: {first}");
    assert!(
        b.answer("eden:board").is_ok(),
        "whoever walked to it is in it"
    );
    assert!(
        c.answer("eden:board").is_err(),
        "whoever was far off is not"
    );
    let ride = place.stands(Duration::from_secs(40));
    assert!(
        beside(ride.now().at, to.map(|v| v * 1_000), 300),
        "{:?}",
        ride.now()
    );
    let sits = place.on_foot(second).last().and_then(|r| r.seat);
    assert_eq!(sits, Some(place.thing), "it came along");
    drop(served);
    place.end();
}

/// The spans of world time in which the thing of `ride` stands on its way, µs: goes less than half a metre a second, so
/// a stand of one tick counts too, with its braking to it and its setting off. Those less than a second apart are one.
/// From its first course on, up to where it is put down for good or, while it is on its way, up to now.
fn stood(ride: &Ride) -> Vec<(Micros, Micros)> {
    let first = ride.legs.iter().find(|l| l.3.is_some());
    let from = first.expect("it went").0;
    let to = match ride.stands() {
        true => ride.legs.last().unwrap().0,
        false => answers::now() + 1_000_000,
    };
    let mut out: Vec<(Micros, Micros)> = Vec::new();
    // Its first second is its setting off, the last before it is put down its coming to the end.
    for t in (from + 1_000_000..to - 1_000_000).step_by(50_000) {
        if !beside(ride.at(t).at, ride.at(t + 50_000).at, 25) {
            continue;
        }
        match out.last_mut().filter(|s| t - s.1 < 1_000_000) {
            Some(s) => s.1 = t + 50_000,
            None => out.push((t, t + 50_000)),
        }
    }
    out
}

/// Waits until `ride` of the first driven thing is as `is` says, at most `most`.
fn until(place: &Place, most: Duration, is: impl Fn(&Ride) -> bool) {
    let from = Instant::now();
    while !is(&place.ride()) {
        assert!(from.elapsed() < most, "not so after {most:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// How long until the course the thing is on ends, µs; none while it is on none.
fn left(ride: &Ride) -> Option<Micros> {
    let table = ride.legs.last()?.3.as_ref()?;
    let phase = table.phase(answers::now()).ok()?.0;
    Some(table.legs.last()?.start - phase)
}

/// `thing` goes through `goals`, each but the first asked while it is about to come to the one before: it stands nowhere on
/// the way, its riders are in it all along, and it comes to the last. One it cannot come to is refused meanwhile, and it
/// comes to where it was steered before.
fn goes_through(name: &str, thing: Thing, goals: &[[i64; 2]]) {
    let place = Place::with(name, &[thing]);
    let served = serve(&place.dir);
    let (mut a, driver) = place.join(1);
    a.form("ride", place.thing);
    a.done("carrier:steer", place.thing, there(goals[0]));
    let about_to = |place: &Place| {
        until(place, Duration::from_secs(120), |r| {
            left(r).is_some_and(|l| l < 9_500_000)
        });
    };
    for goal in &goals[1..] {
        about_to(&place);
        a.done("carrier:steer", place.thing, there(*goal));
    }
    about_to(&place);
    // Where a post stands, onward of them all.
    let not = a.act("carrier:steer", Some(place.thing), there(BOXES[0].1));
    let goes = !place.ride().stands();
    let why = not.expect_err("there is no way into the post");
    println!("while it goes on: {goes}; {why}");
    assert!(why.starts_with("no-way"), "{why}");
    assert!(
        !goes || why.contains("it goes on to where it was steered"),
        "{why}"
    );
    let ride = place.stands(Duration::from_secs(60));
    let (gone, _) = ride.check(&[]);
    let end = ride.now();
    println!(
        "{name}: {:.1} m, {} courses, stood {:?}",
        gone as f64 / 1e6,
        ride.legs.iter().filter(|l| l.3.is_some()).count(),
        stood(&ride)
    );
    assert_eq!(stood(&ride), [], "it stands nowhere on its way");
    let last = goals[goals.len() - 1].map(|v| v * 1_000);
    assert!(beside(end.at, last, 300), "at the last of them: {end:?}");
    let rows = place.on_foot(driver);
    assert_eq!(rows.last().and_then(|r| r.seat), Some(place.thing));
    a.form("stand", driver);
    let out = last_at(&place.on_foot(driver));
    assert!(beside(out, end.at, 2_500), "out beside it");
    drop(served);
    place.end();
}

#[test]
fn a_bicycle_goes_on_through_places_asked_in_time() {
    let goals = [[20_000, -30_000], [0, -80_000], [-25_000, -90_000]];
    goes_through("bicycle-on", BICYCLE, &goals);
}

#[test]
fn a_car_goes_on_through_places_asked_in_time() {
    let goals = [[20_000, -60_000], [70_000, -70_000], [120_000, -110_000]];
    goes_through("car-on", CAR, &goals);
}

/// Steered back to behind it, a car brakes, stands and turns, as ever; asked for a place onward while it is still far from
/// the end of its way, too. And whoever steps before it while the way on is laid on is waited for and then gone round, to
/// the later place, with no more stands than that one.
#[test]
fn a_car_on_its_way_still_turns_back_and_still_waits() {
    let place = Place::with("car-turns", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    let (mut b, other) = place.join(2);
    a.form("ride", place.thing);
    let to = [
        [20_000, -60_000],
        [20_000, 0],
        [70_000, -70_000],
        [120_000, -110_000],
    ];
    a.done("carrier:steer", place.thing, there(to[0]));
    until(&place, Duration::from_secs(60), |r| {
        left(r).is_some_and(|l| l < 5_000_000)
    });
    a.done("carrier:steer", place.thing, there(to[1]));
    let ride = place.ride();
    let turned = stood(&ride);
    println!("steered back it stood {turned:?}");
    assert_eq!(turned.len(), 1, "it stands once, and turns");
    let ride = place.stands(Duration::from_secs(90));
    assert!(beside(ride.now().at, to[1].map(|v| v * 1_000), 300));
    // One walks onto the way ahead and stays there.
    let way = [[90_000, -86_000], [96_000, -78_000]];
    b.done("eden:walk", place.ground, on_foot(way[1]));
    a.done("carrier:steer", place.thing, there(to[2]));
    until(&place, Duration::from_secs(60), |r| {
        left(r).is_some_and(|l| l < 9_500_000)
    });
    let before = answers::now();
    b.send("eden:walk", Some(place.ground), on_foot(way[0]));
    a.done("carrier:steer", place.thing, there(to[3]));
    let ride = place.stands(Duration::from_secs(120));
    let end = ride.now();
    let since: Vec<_> = (stood(&ride).into_iter())
        .filter(|s| s.0 > before)
        .collect();
    let (_, near) = ride.check(&place.on_foot(other));
    println!("asked in time it stood {since:?}; {near} um from who stepped before it");
    assert!(near > 0, "never through anybody");
    assert!(since.len() <= 1, "for whom it lets by and for nothing else");
    assert!(beside(end.at, to[3].map(|v| v * 1_000), 300), "{end:?}");
    drop(served);
    place.end();
}

/// Steered elsewhere in the last second of its way, too late for a way to be laid on and for it to stand before its end: it
/// comes to that end, is put down there once, and goes to the new place from there, onward or back. That steer is
/// answered as any other that is gone to.
#[test]
fn a_car_steered_in_its_last_second_goes_there_from_where_it_stands() {
    let place = Place::with("car-late", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    a.form("ride", place.thing);
    let to = [[20_000, -60_000], [60_000, -70_000], [20_000, -60_000]];
    a.done("carrier:steer", place.thing, there(to[0]));
    for (what, k) in [("onward", 1), ("back", 2)] {
        until(&place, Duration::from_secs(60), |r| {
            left(r).is_some_and(|l| l < 1_200_000)
        });
        let asked = answers::now();
        a.done("carrier:steer", place.thing, there(to[k]));
        let ride = place.ride();
        let was = ride.legs.iter().rfind(|l| l.0 <= asked).unwrap();
        assert!(was.3.is_some(), "SETUP: it was asked under way");
        let mut since = ride.legs.iter().skip_while(|l| l.0 <= asked);
        let down = since.find(|l| l.3.is_none()).expect("it is put down");
        let end = to[k - 1].map(|v| v * 1_000);
        assert!(beside([down.1.x, down.1.z], end, 300), "{:?}", down.1);
        let off: Vec<Micros> = since.filter(|l| l.3.is_some()).map(|l| l.0).collect();
        println!(
            "{what}: asked at {asked}, put down at {}, off at {off:?}",
            down.0
        );
        assert_eq!(off.len(), 1, "it stands once, and goes");
    }
    let ride = place.stands(Duration::from_secs(90));
    ride.check(&[]);
    let end = ride.now();
    assert!(beside(end.at, to[2].map(|v| v * 1_000), 300), "{end:?}");
    drop(served);
    place.end();
}

/// The world is killed just after a way was laid on, and served again: the car goes on over it without a stand.
#[test]
fn a_way_laid_on_is_gone_after_a_restart() {
    let place = Place::with("car-on-restart", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, driver) = place.join(1);
    a.form("ride", place.thing);
    let to = [[20_000, -60_000], [90_000, -80_000]];
    a.done("carrier:steer", place.thing, there(to[0]));
    until(&place, Duration::from_secs(60), |r| {
        left(r).is_some_and(|l| l < 9_500_000)
    });
    a.done("carrier:steer", place.thing, there(to[1]));
    drop(a);
    drop(served);
    let served = serve(&place.dir);
    let ride = place.stands(Duration::from_secs(90));
    let end = ride.now();
    ride.check(&[]);
    println!("after the restart it stands at {end:?}");
    assert_eq!(stood(&ride), [], "it stands nowhere on its way");
    assert!(beside(end.at, to[1].map(|v| v * 1_000), 300), "{end:?}");
    let rows = place.on_foot(driver);
    assert_eq!(rows.last().and_then(|r| r.seat), Some(place.thing));
    drop(served);
    place.end();
}

/// How far right of the middle of the road it is on `p` is, µm, as it faces, and how far it faces off the road's line,
/// millidegrees; `None` off [`ROADS`], and within 25 m of where they meet.
fn right_of_middle(p: Pose) -> Option<(i64, i64)> {
    let [north, east] = ROADS.map(|r| r.1);
    let (x, z) = (p.at[0] - north[0][0] * 1_000, p.at[1] - east[0][1] * 1_000);
    if x.abs().max(z.abs()) < 25_000_000 {
        return None;
    }
    // The right of a direction (dx, dz) is (-dz, dx): facing -z it is +x, facing +x it is +z.
    let half = ROAD_WIDE * 500;
    let down = |yaw: i64, along: i64| (yaw - along + 540_000).rem_euclid(360_000) - 180_000;
    let (off, a, b) = if x.abs() <= half && z > 0 {
        (x, 180_000, 0)
    } else if z.abs() <= half && x > 0 {
        (z, 90_000, 270_000)
    } else {
        return None;
    };
    // `a` has the greater coordinate on its right, `b` on its left.
    let by = [down(p.yaw, a).abs(), down(p.yaw, b).abs()];
    Some(if by[0] < by[1] {
        (off, by[0])
    } else {
        (-off, by[1])
    })
}

/// A car goes over open ground to a road, along it and round its corner, and a bicycle comes the other way: each keeps to
/// its own right, they pass each other there without a wait, and each comes to its place. Back again they do the same.
#[test]
fn a_car_and_a_bicycle_keep_to_the_right_of_the_road_and_pass_each_other() {
    let place = Place::with("roads", &[ROAD_CAR, ROAD_BICYCLE]);
    let served = serve(&place.dir);
    let ids = [place.thing, place.im.nodes[ROAD_BICYCLE.name]];
    let (mut a, _) = place.join(1);
    let (mut b, _) = place.join(2);
    b.done("eden:walk", place.ground, on_foot([181_500, -123_000]));
    a.form("ride", ids[0]);
    b.form("ride", ids[1]);
    // Each comes onto the road, and leaves it, on the side its own lane is on where the other is near: neither crosses the
    // other's lane before it, where one would have to wait.
    let to = [[170_000, -128_000], [110_000, 5_000]];
    let back = [[30_000, 12_000], [180_000, -125_000]];
    let mut trips = Vec::new();
    for to in [to, back] {
        trips.push(answers::now());
        a.done("carrier:steer", ids[0], there(to[0]));
        b.done("carrier:steer", ids[1], there(to[1]));
        for k in [0, 1] {
            let ride = place.stands_of(k, Duration::from_secs(200));
            let end = ride.now();
            assert!(
                beside(end.at, to[k].map(|v| v * 1_000), 300),
                "{k}: {end:?}"
            );
        }
    }
    let rides = [place.ride_of(0), place.ride_of(1)];
    let waited = [0, 1].map(|k| {
        let waits = rides[k].said.iter();
        let waits = waits.filter(|s| matches!(s.1, Some(Does::Waits { .. })));
        let waits = waits.inspect(|(at, does)| {
            let [p, q] = [rides[k].at(*at), rides[1 - k].at(*at)];
            println!("{k} waits at {p:?}, the other at {q:?}: {does:?}");
        });
        waits.count()
    });
    trips.push(answers::now());
    for (k, ride) in rides.iter().enumerate() {
        ride.check(&[]);
        for (n, trip) in trips.windows(2).enumerate() {
            // From where it is first in its lane to where it is last: before, it comes onto the road, and after, it leaves it.
            let on = (trip[0]..trip[1]).step_by(50_000);
            let on = on.filter_map(|t| right_of_middle(ride.at(t)));
            let lane =
                |(right, off): (i64, i64)| (right - 2_000_000).abs() < 350_000 && off < 5_000;
            let on: Vec<bool> = on.map(lane).collect();
            let first = on.iter().position(|is| *is).unwrap_or(0);
            let last = on.iter().rposition(|is| *is).unwrap_or(0);
            let out = on.iter().take(last).skip(first).filter(|is| !**is).count();
            let all = last - first;
            println!("{k}, trip {n}: {all} ticks from lane to lane, {out} out of it");
            assert!(all > 150 && out == 0, "{k}, trip {n}: {all}, {out}");
        }
    }
    assert_eq!(waited, [0, 0], "neither waits for anybody");
    let near = nearest(&rides);
    println!("nearest to each other {:.3} m", near as f64 / 1e6);
    assert!(
        (1_000_000..4_000_000).contains(&near),
        "they pass each other, each in its lane: {near}"
    );
    drop(served);
    place.end();
}

/// Two cars, each steered past where the other stands. Neither goes into the other, and both come to stand: each where it
/// was steered to, or put down short of it because of the other, with that said. Then each driver gets out. They have
/// room to go round each other here; where they have none is
/// [`two_cars_that_cannot_pass_wait_for_each_other_and_all_get_out`].
#[test]
fn two_cars_steered_toward_each_other_both_come_to_a_stand() {
    let other = Thing {
        name: "car-2",
        at: [20_000, -70_000],
        ..CAR
    };
    let place = Place::with("two-cars", &[CAR, other]);
    let served = serve(&place.dir);
    let ids = [place.thing, place.im.nodes["car-2"]];
    let (mut a, one) = place.join(1);
    let (mut b, two) = place.join(2);
    b.done("eden:walk", place.ground, on_foot([22_000, -70_000]));
    a.form("ride", ids[0]);
    b.form("ride", ids[1]);
    // Clear of where the other stood, so that each has a place there.
    let to = [[20_000, -76_000], [20_000, 14_000]];
    a.done("carrier:steer", ids[0], there(to[0]));
    b.done("carrier:steer", ids[1], there(to[1]));
    let rides = [0, 1].map(|k| place.stands_of(k, Duration::from_secs(240)));
    let rides = [place.ride_of(0), rides.into_iter().nth(1).unwrap()];
    for (k, ride) in rides.iter().enumerate() {
        ride.check(&[]);
        let last = ride.said.iter().rev().find_map(|(_, does)| *does);
        println!(
            "car {k} stands at {:?}, steered to {:?}: {last:?}",
            ride.now(),
            to[k]
        );
        let there = beside(ride.now().at, to[k].map(|v| v * 1_000), 300);
        let short = matches!(last, Some(Does::Stops { on: Some(on) }) if on == ids[1 - k]);
        assert!(there || short, "there, or put down before the other");
        for (at, does) in &ride.said {
            if let Some(does) = does {
                waits_an_end(does, ids[1 - k], &format!("car {k} at {at}"));
            }
        }
    }
    // At no tick is one in the other.
    let near = nearest(&rides);
    println!("nearest to each other {:.3} m", near as f64 / 1e6);
    assert!(near > 0, "never one in the other");
    a.form("stand", one);
    b.form("stand", two);
    drop(served);
    place.end();
}

/// Two cars meet in a street they cannot pass each other in: at least one says that it waits for the other, neither ever
/// goes into the other or a wall, both come to a stand, and all four in them get out.
#[test]
fn two_cars_that_cannot_pass_wait_for_each_other_and_all_get_out() {
    let place = Place::with("street", &STREET_CARS);
    let served = serve(&place.dir);
    let ids = STREET_CARS.map(|c| place.im.nodes[c.name]);
    let mut who: Vec<(Client, Id)> = (1..=4).map(|n| place.join(n)).collect();
    for (k, (hand, _)) in who.iter_mut().enumerate() {
        // Beside their car first: the first two to the one, the others to the other.
        let car = STREET_CARS[k / 2].at;
        let by = [car[0] + 3_000, car[1] - 1_000 + 2_000 * (k as i64 % 2)];
        hand.done("eden:walk", place.ground, on_foot(by));
        hand.form(["ride", "board"][k % 2], ids[k / 2]);
    }
    let to = [[92_000, -115_000], [108_000, -245_000]];
    who[0].0.send("carrier:steer", Some(ids[0]), there(to[0]));
    who[2].0.send("carrier:steer", Some(ids[1]), there(to[1]));
    for k in [0, 2] {
        assert_eq!(who[k].0.answer("carrier:steer"), Ok(()));
    }
    let rides = [0, 1].map(|k| place.stands_of(k, Duration::from_secs(240)));
    let rides = [place.ride_of(0), rides.into_iter().nth(1).unwrap()];
    let mut waited = 0;
    for (k, ride) in rides.iter().enumerate() {
        ride.check(&[]);
        for (at, does) in &ride.said {
            if let Some(Does::Waits { on, .. }) = does {
                println!("car {k} at {at}: it waits for {on:?}");
                waited += usize::from(*on == Some(ids[1 - k]));
                waits_an_end(&does.unwrap(), ids[1 - k], &format!("car {k} at {at}"));
            }
        }
        let last = ride.said.iter().rev().find_map(|(_, does)| *does);
        println!(
            "car {k} stands at {:?}, steered to {:?}: {last:?}",
            ride.now(),
            to[k]
        );
    }
    assert!(waited > 0, "one says that it waits for the other");
    let near = nearest(&rides);
    println!("nearest to each other {:.3} m", near as f64 / 1e6);
    assert!(near > 0, "never one in the other");
    for (k, (hand, body)) in who.iter_mut().enumerate() {
        hand.form("stand", *body);
        let out = last_at(&place.on_foot(*body));
        assert!(beside(out, rides[k / 2].now().at, 3_000), "out beside it");
    }
    drop(served);
    place.end();
}

/// What it waits for has an end: 20 s in all for `other`, a vehicle that may drive by or go first, 4 s for anything else.
fn waits_an_end(does: &Does, other: Id, tag: &str) {
    if let Does::Waits {
        since, until, on, ..
    } = does
    {
        let most = if *on == Some(other) { 20 } else { 4 };
        assert!(until - since <= most * 1_000_000, "{tag}: {does:?}");
    }
}

/// How near the outline of one of two things came to the other's at any tick from the first's setting off to the last's
/// stand, µm; 5 m where never nearer.
fn nearest(rides: &[Ride; 2]) -> i64 {
    let start = rides[0].legs[1].0.min(rides[1].legs[1].0);
    let end = rides.iter().map(|r| r.legs.last().unwrap().0).max();
    let mut near = 5_000_000;
    for t in (start..=end.unwrap()).step_by(50_000) {
        let [p, q] = [0, 1].map(|k| rides[k].at(t));
        let one = Swept::standing(&rides[0].make, p);
        for corner in outline(&rides[1].make, q) {
            near = one.nearer(corner, near).unwrap_or(near);
        }
    }
    near
}

/// A car with four in it, told to stop on its way, stands short of where it was steered; two others then come to stand
/// where those on its one side get out. All four get out all the same, beside it, without a jump, and into nobody.
#[test]
fn a_car_put_down_short_with_a_side_shut_lets_all_four_out() {
    let place = Place::with("car-side", &[CAR]);
    let served = serve(&place.dir);
    let mut who: Vec<(Client, Id)> = (1..=6).map(|n| place.join(n)).collect();
    who[0].0.form("ride", place.thing);
    for (hand, _) in &mut who[1..4] {
        hand.form("board", place.thing);
    }
    let to = [START[0], START[1] - 80_000];
    who[0].0.done("carrier:steer", place.thing, there(to));
    std::thread::sleep(Duration::from_secs(6));
    who[3].0.done("carrier:stop", place.thing, BTreeMap::new());
    let ride = place.stands(Duration::from_secs(20));
    let end = ride.now();
    assert!(!beside(end.at, to.map(|v| v * 1_000), 5_000), "short of it");
    // Where its entry has those on its right get out: 1.2 m from its middle, 0.15 m before and 0.75 m behind it.
    let (sin, cos) = (end.yaw as f64 / 1e3).to_radians().sin_cos();
    let spots = [150.0, -750.0].map(|z| {
        let x = -1_200.0;
        let by = [x * cos + z * sin, z * cos - x * sin].map(|v: f64| v.round() as i64);
        [end.at[0] / 1_000 + by[0], end.at[1] / 1_000 + by[1]]
    });
    for ((hand, _), at) in who[4..].iter_mut().zip(spots) {
        hand.done("eden:walk", place.ground, on_foot(at));
    }
    let shut = [4, 5].map(|k: usize| last_at(&place.on_foot(who[k].1)));
    for (at, spot) in shut.iter().zip(spots) {
        assert!(beside(*at, spot.map(|v| v * 1_000), 300), "SETUP: {at:?}");
    }
    for (hand, body) in &mut who[..4] {
        hand.form("stand", *body);
        let rows = place.on_foot(*body);
        let out = last_at(&rows);
        println!("one of them got out to {out:?}; it stands at {end:?}");
        assert!(beside(out, end.at, 3_500), "out beside it");
        let on = rows.iter().rposition(|r| r.seat == Some(place.thing));
        let jumps = jumps(&rows[on.expect("in it")..]).0;
        assert!(jumps.is_empty(), "no jump out of it: {jumps:?}");
        for at in shut {
            assert!(!beside(out, at, 400), "not into whoever stands there");
        }
    }
    drop(served);
    place.end();
}

/// The edge of a thing of `make` at `p`: a point every 100 mm of it.
fn outline(make: &Make, p: Pose) -> Vec<[i64; 2]> {
    let turn = replica::pose::Quat::from_yaw_mdeg(p.yaw).unwrap();
    let [w, d] = make.half;
    let put = |x: i64, z: i64| {
        let v = turn.rotate(Vec3::new(x, 0, z)).unwrap();
        [p.at[0] + v.x, p.at[1] + v.z]
    };
    let mut out = Vec::new();
    for k in (-w..=w).step_by(100_000) {
        out.extend([put(k, -d), put(k, d)]);
    }
    for k in (-d..=d).step_by(100_000) {
        out.extend([put(-w, k), put(w, k)]);
    }
    out
}

/// A car and two who carry a rack frame across its way, set off so that both come to the crossing together. The car
/// touches neither carrier, the crew comes across with its load and sets it down, and the car comes to its place.
#[test]
fn a_car_and_a_crew_with_a_load_pass_each_other() {
    use sim::activity::carry::Load;
    let place = Place::with("crew", &[CAR]);
    let served = serve(&place.dir);
    let (mut d, driver) = place.join(1);
    let (mut a, one) = place.join(2);
    let (mut b, two) = place.join(3);
    let load = place.im.nodes[LOAD.0];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction/rack_upright.json");
    let entry = json::parse(&std::fs::read_to_string(entry).unwrap()).unwrap();
    // It stands: its carriers take it along the line they stand on, west to east.
    let [back, front] = Load::of(&entry).unwrap().places();
    let by = |x: i64, along: i64| {
        BTreeMap::from([(
            1,
            Value::Array(vec![int(x * 1_000 + along), int(0), int(LOAD.1[1] * 1_000)]),
        )])
    };
    a.done("eden:walk", place.ground, by(LOAD.1[0], front));
    b.done("eden:walk", place.ground, by(LOAD.1[0], back));
    let kinds = std::fs::read_to_string(place.dir.join("world.kinds")).expect("world.kinds");
    let kind = (kinds.lines())
        .filter_map(|l| l.strip_prefix("# souls-boot-activity "))
        .filter_map(|l| l.split_once(' ').map(|(_, a)| a))
        .find(|a| a.split('@').next() == Some("mars:carry_activity"))
        .expect("the carry's activity is served");
    let (name, hash) = kind.split_once('@').unwrap();
    let kind = Value::Array(vec![
        Value::Text(Name::new(name).unwrap()),
        Value::Bytes(replica::encode::from_hex(hash).unwrap()),
    ]);
    let offer = BTreeMap::from([
        (1, kind),
        (2, Value::Text(Name::new("mars:front").unwrap())),
        (3, Value::Array(vec![two.to_value()])),
    ]);
    a.done("activity:offer", place.ground, offer);
    let mut carry = None;
    for p in parts(&place.dir) {
        for e in p.effects {
            let Body::Changes(cs) = e.body else { continue };
            for c in cs {
                if let Change::Create { node, kind, .. } = c.change
                    && kind.as_str().contains("carry_activity")
                {
                    carry = Some(node);
                }
            }
        }
    }
    let carry = carry.expect("the carry in the log");
    b.done("activity:accept", carry, BTreeMap::new());
    a.done("carry:lift", carry, BTreeMap::from([(1, load.to_value())]));
    d.form("ride", place.thing);
    let to = [20_000, -76_000];
    d.done("carrier:steer", place.thing, there(to));
    // Across the car's way, 8 m on the far side of it, while the car comes.
    std::thread::sleep(Duration::from_secs(2));
    let over = 12_000;
    let mut end = Ok(());
    for _ in 0..3 {
        // Walk parameter 4: the crew that walks with its load.
        let with = |along| {
            let mut p = by(over, along);
            p.insert(4, carry.to_value());
            p
        };
        a.send("eden:walk", Some(place.ground), with(front));
        b.send("eden:walk", Some(place.ground), with(back));
        end = a.answer("eden:walk").and(b.answer("eden:walk"));
        if end.is_ok() {
            break;
        }
    }
    let ride = place.stands(Duration::from_secs(120));
    assert!(end.is_ok(), "the crew comes across: {end:?}");
    b.done("carry:set-down", carry, BTreeMap::new());
    a.done("activity:leave", carry, BTreeMap::new());
    b.done("activity:leave", carry, BTreeMap::new());
    assert!(
        beside(ride.now().at, to.map(|v| v * 1_000), 300),
        "{:?}",
        ride.now()
    );
    for who in [one, two] {
        let (_, near) = ride.check(&place.on_foot(who));
        println!("nearest to a carrier {:.3} m", near as f64 / 1e6);
        assert!(near >= 200_000, "{near} µm from a carrier");
    }
    d.form("stand", driver);
    drop(served);
    place.end();
}

/// A Soul walks across a car's way while it comes: it stands before the ground the car needs, says on its body for which
/// thing, since when and until when at most, and walks on once the car has gone by. The car does not stop for it.
#[test]
fn whoever_lets_a_car_by_says_for_what_and_for_how_long_at_most() {
    let place = Place::with("lets-by", &[CAR]);
    let served = serve(&place.dir);
    let (mut a, _) = place.join(1);
    let (mut b, other) = place.join(2);
    b.done("eden:walk", place.ground, on_foot([17_400, -40_000]));
    a.form("ride", place.thing);
    let to = [20_000, -76_000];
    a.done("carrier:steer", place.thing, there(to));
    let from = Instant::now();
    // From there it needs the ground at -40 m before a walker is on it.
    while place.ride().now().at[1] > -12_000_000 {
        assert!(from.elapsed() < Duration::from_secs(60), "the car comes");
        std::thread::sleep(Duration::from_millis(200));
    }
    b.done("eden:walk", place.ground, on_foot([23_000, -40_000]));
    let ride = place.stands(Duration::from_secs(60));
    let mut said = Vec::new();
    for p in parts(&place.dir) {
        for e in p.effects {
            let at = e.envelope.at;
            let Body::Changes(cs) = e.body else { continue };
            for c in cs {
                if let Change::Set {
                    node, field, to, ..
                } = c.change
                    && (node, field) == (other, F_LETS_BY)
                    && let Value::Map(m) = to
                {
                    let us = |k| m.get(&k).and_then(replica::sky::as_int);
                    said.push((at, m.get(&1).cloned(), us(2), us(3)));
                }
            }
        }
    }
    println!("it said: {said:?}");
    let [(at, by, since, until), .., (_, none, ..)] = &said[..] else {
        panic!("it says that it lets the car by, and that it no longer does: {said:?}")
    };
    assert_eq!((by, none), (&Some(place.thing.to_value()), &None));
    let (since, until) = (since.unwrap(), until.unwrap());
    assert!(
        since <= *at && *at < until && until - since < 12_000_000,
        "{said:?}"
    );
    assert!(
        !ride
            .said
            .iter()
            .any(|s| matches!(s.1, Some(Does::Waits { .. }))),
        "the car went by without a stop: {:?}",
        ride.said
    );
    let (_, near) = ride.check(&place.on_foot(other));
    assert!(near >= 200_000, "{near} µm from the walker");
    drop(served);
    place.end();
}

/// The same rule for what is no road vehicle: a sofa on castors goes 30 m over the square and stands there.
#[test]
fn a_sofa_on_castors_goes_by_the_same_rule() {
    let place = Place::with("sofa", &[SOFA]);
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    a.form("ride", place.thing);
    let to = [20_000, -8_000];
    a.done("carrier:steer", place.thing, there(to));
    let ride = place.stands(Duration::from_secs(90));
    let (gone, _) = ride.check(&[]);
    let end = ride.now();
    println!("{:.1} m to {end:?}", gone as f64 / 1e6);
    assert!(
        gone >= 29_000_000 && beside(end.at, to.map(|v| v * 1_000), 300),
        "{end:?}"
    );
    a.form("stand", me);
    let rows = place.on_foot(me);
    assert!(beside(last_at(&rows), end.at, 1_800), "off beside it");
    drop(served);
    place.end();
}
