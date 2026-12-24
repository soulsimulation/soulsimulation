//! #4932 in a served world: a thing whose entry says it is driven on level ground travels, by one rule for them all.
//!
//! N2's test world (`testworld::generate`), served by `worldd serve` from `worldd seed` with the library's entries as
//! they are (`content/kinds`), with a bicycle on the open square (its entry's `vehicle`), a wall 60 m long across its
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

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use replica::effects::{Actor, Body, Change, TransferRec};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::Vec3;
use replica::rules::json::{self, Value as Json};
use replica::schedule::course::{Course, Table};
use replica::schedule::{F_COURSE, F_STEER};
use replica::sky::int;
use replica::time::Micros;
use sim::courses::driven::{Make, Pose, Swept, pose_of};
use sim::ground::scene::Solid;
use worldd::answers::{self, JOIN};
use worldd::engine::driven::{Does, order_of};

mod body_steps;
use body_steps::{Row, flat, jumps, parts, rows};
mod world_child;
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
            expiry: answers::now() + 300_000_000,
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

/// Where the bicycle stands at the start, mm.
const START: [i64; 2] = [20_000, 22_000];

fn world() -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let on_ground = |id: &str, kind: &str, [x, z]: [i64; 2], solids: &str| {
        json::parse(&format!(
            r#"{{"id": "{id}", "def": "{kind}@1", "ref": "{kind}@1", "parent": null,
                "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "{id}",
                "solids": [{solids}]}}"#
        ))
        .unwrap()
    };
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => {
                let hash = replica::ids::sha256(b"souls/testworld/core-bicycle@1");
                let hash = replica::encode::to_hex(&hash);
                let kind = format!(
                    r#"{{"ref": "core-bicycle@1", "hash": "{hash}", "name": "core:bicycle", "form": "point"}}"#
                );
                a.push(json::parse(&kind).unwrap());
            }
            ("things", Json::Arr(a)) => {
                a.push(on_ground(
                    "bicycle",
                    "core-bicycle",
                    START,
                    "[0, 0, 100, 850, 0, 0, 1000, 0, 0]",
                ));
                for (id, at, half) in BOXES {
                    let solid = format!("[0, 0, {}, {}, 0, 0, 2000, 5, 0]", half[0], half[1]);
                    a.push(on_ground(id, "testworld-box", at, &solid));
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
    bicycle: Id,
    ground: Id,
}

impl Place {
    fn new(name: &str) -> Place {
        let text = world();
        let im = import_eden::load(&text).expect("the world loads");
        let base = std::env::var_os("DRIVEN_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let tmp = base.join(format!("driven-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let facts = tmp.join("facts.json");
        std::fs::write(&facts, text).unwrap();
        let dir = tmp.join("w");
        let seeded = Command::new(env!("CARGO_BIN_EXE_worldd"))
            .args(["seed", "--facts"])
            .arg(&facts)
            .arg("--dir")
            .arg(&dir)
            .arg("--entries")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds"))
            .args(["--souls", "0", "--at", "0,26"])
            .output()
            .unwrap();
        assert!(
            seeded.status.success(),
            "seed: {}",
            String::from_utf8_lossy(&seeded.stderr)
        );
        let (bicycle, ground) = (im.nodes["bicycle"], im.nodes["ground"]);
        Place {
            dir,
            im,
            bicycle,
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

    /// The bicycle over its whole life so far, as the log has it.
    fn ride(&self) -> Ride {
        Ride::read(&self.dir, self.bicycle)
    }

    /// Waits until the bicycle stands on no course, at most `most`; the ride then.
    fn stands(&self, most: Duration) -> Ride {
        let from = Instant::now();
        loop {
            let ride = self.ride();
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

    /// The rows of `body`, those in the bicycle's saddle where the bicycle was put last, and their jumps: none while it
    /// is on foot.
    fn on_foot(&self, body: Id) -> Vec<Row> {
        rows(&self.dir, &self.im.tree, &[self.bicycle], body)
    }

    fn end(self) {
        let _ = std::fs::remove_dir_all(self.dir.parent().unwrap());
    }
}

/// Where a thing is over time, by the log.
struct Ride {
    make: Make,
    /// From when on: where it is put and how it is turned, and the course it is on.
    legs: Vec<(Micros, Vec3, i64, Option<Table>)>,
    /// What it said of its driver and its waits, each from when on.
    said: Vec<(Micros, Option<Does>)>,
    /// The world time of the log's first tick with an effect, and that tick.
    clock: (u64, Micros),
}

/// A thing of half sizes `x` and `z`, µm, as fast as a bicycle.
fn make(x: i64, z: i64) -> Make {
    let size = Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: 0,
        loose: false,
        lying: false,
    };
    Make::new(&[size], vec![[-600_000, 0]], None, 5_000_000).unwrap()
}

impl Ride {
    fn read(dir: &Path, thing: Id) -> Ride {
        let mut ride = Ride {
            make: make(275_000, 900_000),
            legs: Vec::new(),
            said: Vec::new(),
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
                                    ride.legs.push((at, pose.position, 0, None));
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
            for (name, at, half) in BOXES {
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
    let near = [6_500, -14_000];
    b.done("eden:walk", place.ground, on_foot(near));
    a.form("ride", place.bicycle);
    let to = [20_000, START[1] - 300_000];
    // A passenger's word is no driver's, and who is not in the saddle steers nothing.
    let not = b.act("carrier:steer", Some(place.bicycle), there(to));
    assert!(not.is_err_and(|e| e.starts_with("not-aboard")));
    a.done("carrier:steer", place.bicycle, there(to));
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

/// No way that fits: into a pen with no gate. Refused by name before anything moves, with about the nearest place it can
/// come to; a steer there is taken.
#[test]
fn a_place_it_cannot_come_to_is_refused_with_the_nearest_it_can() {
    let place = Place::new("no-way");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    a.form("ride", place.bicycle);
    let why = a
        .act(
            "carrier:steer",
            Some(place.bicycle),
            there([-20_000, -64_000]),
        )
        .expect_err("no way into the pen");
    assert!(why.starts_with("no-way-for-its-size"), "{why}");
    assert!(place.ride().legs.iter().all(|l| l.3.is_none()), "unmoved");
    let near = why
        .split("can come to (")
        .nth(1)
        .expect("the nearest place");
    let near: Vec<f64> = near
        .split(')')
        .next()
        .unwrap()
        .split(", ")
        .map(|n| n.parse().unwrap())
        .collect();
    let near = [0, 1].map(|k| (near[k] * 1_000.0).round() as i64);
    a.done("carrier:steer", place.bicycle, there(near));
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
    a.form("ride", place.bicycle);
    // While it stands, too, a stop holds against the steer before it, and of two steers the later: the first is for the
    // pen, whose search is long, and is answered as soon as it is overtaken.
    let pen = there([-20_000, -64_000]);
    let asked = Instant::now();
    a.send("carrier:steer", Some(place.bicycle), pen.clone());
    a.send("carrier:stop", Some(place.bicycle), BTreeMap::new());
    a.send("carrier:steer", Some(place.bicycle), pen);
    a.send("carrier:steer", Some(place.bicycle), there([0, -40_000]));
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
    a.done("carrier:steer", place.bicycle, there([0, -70_000]));
    b.done("eden:walk", place.ground, on_foot([0, -54_000]));
    std::thread::sleep(Duration::from_millis(2_500));
    // Steered back at the last moment and then told to stop: the stop holds, whenever the other way is found.
    a.send("carrier:steer", Some(place.bicycle), there([0, -40_000]));
    a.send("carrier:stop", Some(place.bicycle), BTreeMap::new());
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
        a.form("ride", place.bicycle);
        let to = [START, [START[0], START[1] - 20_000]][(k + 1) % 2];
        a.done("carrier:steer", place.bicycle, there(to));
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
                let n = r.tree.node(r.tree.handle(place.bicycle)?)?;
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
    a.form("ride", place.bicycle);
    let to = [20_000, -60_000];
    a.done("carrier:steer", place.bicycle, there(to));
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
    let on = rows.iter().rposition(|r| r.seat == Some(place.bicycle));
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
    let its = Swept::standing(&make(100_000, 850_000), end);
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

/// Trial only: what a second and a third rise do to the first, on a bicycle that simply stands.
#[test]
fn trial_rise_asked_twice() {
    let place = Place::new("twice");
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    for (verb, on) in [("eden:rise", None), ("eden:stand", Some(me))] {
        for (n, ms) in [(1, 60), (2, 60), (3, 60), (2, 400), (3, 400), (6, 60)] {
            a.form("ride", place.bicycle);
            for _ in 0..n {
                a.send(verb, on, BTreeMap::new());
                std::thread::sleep(Duration::from_millis(ms));
            }
            println!("TRIAL-TWICE {verb} {n} times, {ms} ms apart:");
            for _ in 0..n {
                let said = a.answer(verb);
                println!("TRIAL-TWICE   {said:?}");
            }
            std::thread::sleep(Duration::from_secs(4));
            let seat = place.on_foot(me).last().expect("a row").seat;
            println!("TRIAL-TWICE   afterwards still in it: {}", seat.is_some());
            if seat.is_some() {
                a.form("stand", me);
            }
        }
    }
    drop(served);
    place.end();
}
