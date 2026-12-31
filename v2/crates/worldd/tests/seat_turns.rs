//! #9310: a seat's own turn is the way its sitter faces. Four Souls sit in at a card table (`games/card_table.json`),
//! one at each side of it, and one plays a drum kit (`music/drum_kit.json`), its stool behind it: each faces the middle
//! of its thing from the tick it begins to sit down to its last tick on its way up, by the world's own record.
//!
//! Before the fix the world turned every sitter the way its thing faces (+z), whatever its seat's `yaw_mdeg` said: three
//! of the four at the table and the drummer sat down and got up facing another way than they were drawn seated.
//!
//! N2's test world (`testworld::generate`), served by `worldd serve` from `worldd seed` with the library's entries as
//! they are (`content/kinds`), both things on the open ground and turned, so a seat's turn is seen added to its
//! thing's. The Souls act through the world's socket. No mind runs.
//!
//! **What is read** ([`turns`]): every row the world's log holds of each body from the start of its sit. On the floor a
//! row's own +x is the body's front; in the seat its pose is the seat's frame, unturned, and the page faces it by the
//! seat's row (`apps/web/src/v2-engine/bridge.ts`), so the row the thing carries is read as the page reads it.
//!
//! Seated, the drummer points at the table, which lies to its right: its right hand (the world's own reading of the way
//! a body in a slot faces; before, its left).
//!
//! `cargo test -p worldd --test seat_turns -- --nocapture` from `v2/` (one world).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use replica::effects::{Body, Change};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::{Pose, Quat, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::tree::Tree;
use worldd::answers::{self, JOIN};

mod body_steps;
use body_steps::parts;
use testkit::world_child;
use world_child::SpawnWorld;

/// The world's end of the gateway's socket, as one Soul.
struct Client(UnixStream, Id, u64, Scope);

impl Client {
    /// `verb` at `target`, done.
    fn done(&mut self, verb: &str, target: Option<Id>) {
        self.done_with(verb, target, BTreeMap::new());
    }

    /// `verb` at `target` with `parameters`, done.
    fn done_with(&mut self, verb: &str, target: Option<Id>, parameters: BTreeMap<u64, Value>) {
        self.2 += 1;
        let i = Intent {
            actor: replica::effects::Actor::Soul(self.1),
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
        self.0
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        self.0.write_all(&bytes).unwrap();
        // A progress answer (kind 3) comes before the act's own: read past.
        loop {
            let mut len = [0u8; 4];
            self.0.read_exact(&mut len).expect("an answer");
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            self.0.read_exact(&mut frame).unwrap();
            let Value::Map(m) = decode(&frame).unwrap().value else {
                panic!("a frame")
            };
            let Some(Value::Map(a)) = m.get(&2) else {
                panic!("an answer")
            };
            match a.get(&3) {
                Some(Value::Uint(3)) => {}
                Some(Value::Uint(1)) => return,
                _ => panic!("{verb}: {a:?}"),
            }
        }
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

/// `worldd serve` on the world in `dir`, once it listens.
fn serve(dir: &Path) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    // The world's stdout stays read: with the pipe closed, its next line would panic the thread that wrote it.
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

/// N2's test world with a card table turned 40 degrees and a drum kit turned 250 on the square in front of the hall.
fn world() -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let kind = |name: &str| {
        json::parse(&format!(
            r#"{{"ref": "core-{name}@1", "hash": "{}", "name": "core:{name}", "form": "point"}}"#,
            replica::encode::to_hex(&replica::ids::sha256(
                format!("souls/testworld/core-{name}@1").as_bytes()
            ))
        ))
        .unwrap()
    };
    let entry = |path: &str| {
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        json::parse(&std::fs::read_to_string(kinds.join(path)).unwrap()).unwrap()
    };
    // Each seat's row as a thing placed of its entry carries it.
    let thing = |id: &str, entry: &Json, (x, z, yaw): (i64, i64, i64)| {
        let Some(Value::Array(rows)) = replica::kinds::defined::slots_of(entry) else {
            panic!("{id}'s seats")
        };
        let slots: Vec<String> = rows
            .iter()
            .map(|r| {
                let r = ints(r);
                format!(
                    r#"{{"n": {}, "id": "s{}", "kind": "seat", "at": [{}, {}, {}], "yaw": {}, "capacity": 1}}"#,
                    r[0], r[0], r[1], r[2], r[3], r[4]
                )
            })
            .collect();
        json::parse(&format!(
            r#"{{"id": "{id}", "def": "core-{id}@1", "ref": "core-{id}@1", "parent": null,
                "pose": [{x}, 0, {z}, {yaw}], "world": [{x}, 0, {z}, {yaw}], "scale_ppm": 1000000, "name": "{id}",
                "solids": [[0, 0, 300, 300, 0, 0, 740, 0, 0]], "slots": [{}]}}"#,
            slots.join(", ")
        ))
        .unwrap()
    };
    let (table, drums) = (entry("games/card_table.json"), entry("music/drum_kit.json"));
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.extend(["card_table", "drum_kit"].map(kind)),
            ("things", Json::Arr(a)) => {
                a.push(thing("card_table", &table, (-6_000, 31_000, 40_000)));
                a.push(thing("drum_kit", &drums, (6_000, 31_000, 250_000)));
            }
            _ => {}
        }
    }
    f.to_json()
}

/// A row of whole numbers.
fn ints(v: &Value) -> Vec<i64> {
    let Value::Array(a) = v else {
        panic!("a row: {v:?}")
    };
    a.iter()
        .map(|v| match v {
            Value::Uint(n) => i64::try_from(*n).unwrap(),
            Value::Nint(n) => -1 - i64::try_from(*n).unwrap(),
            _ => panic!("a whole number: {v:?}"),
        })
        .collect()
}

/// The bodies the log creates, in the order they joined.
fn bodies(dir: &Path) -> Vec<Id> {
    let mut out = Vec::new();
    for p in parts(dir) {
        for e in p.effects {
            if let Body::Changes(cs) = e.body {
                for c in cs {
                    if let Change::Create { node, kind, .. } = c.change
                        && kind.as_str().contains("body")
                    {
                        out.push(node);
                    }
                }
            }
        }
    }
    out
}

/// One row of a body from the start of its sit: its tick, whether it is in the seat, and the way it faces, x and z of
/// length 1 in the world's frame.
struct Turn {
    tick: u64,
    seat: Option<u64>,
    out: [f64; 2],
}

/// `thing` as the seeded tree has it: its turn and its seats' rows, by number.
fn seats(tree: &Tree, thing: Id) -> (Quat, BTreeMap<u64, Vec<i64>>) {
    let n = tree.node(tree.handle(thing).unwrap()).unwrap();
    let Some(Value::Array(rows)) = n.fields().get(&import_eden::F_SLOTS) else {
        panic!("the thing carries its seats")
    };
    let rows = rows.iter().map(ints).map(|r| (r[0] as u64, r)).collect();
    (n.place().unwrap().orientation, rows)
}

fn level(v: Vec3) -> [f64; 2] {
    let (x, z) = (v.x as f64, v.z as f64);
    [x / x.hypot(z), z / x.hypot(z)]
}

/// Every row the log holds of `body` from the tick its sit on `thing` starts (the sit's `souls:form-move`).
fn turns(dir: &Path, tree: &Tree, thing: Id, body: Id) -> Vec<Turn> {
    let (turn, rows) = seats(tree, thing);
    let ahead = |q: Quat, v: Vec3| level(q.rotate(v).unwrap());
    let (mut out, mut sat) = (Vec::new(), false);
    for p in parts(dir) {
        for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            let node = |v: Option<&Value>| v.and_then(|v| replica::effects::read_id(v).ok());
            let Some(Value::Map(r)) = ev.fields.get(&3) else {
                continue;
            };
            sat |= ev.name.as_str() == "souls:form-move"
                && node(ev.fields.get(&2)) == Some(body)
                && node(r.get(&5)) == Some(thing);
        }
        let (true, Some(Value::Uint(tick)), Some(Value::Array(list))) = (
            sat,
            p.rest.get(&answers::TICK),
            p.rest.get(&answers::BODIES),
        ) else {
            continue;
        };
        for v in list {
            let (id, pose, _): (Id, Pose, _) = worldd::bodies::read_row(v).expect("a row reads");
            if id != body {
                continue;
            }
            let facing = match pose.frame.slot {
                Some(s) => {
                    // Its pose there adds no turn: the page adds the seat's, once.
                    assert_eq!(pose.orientation, Quat::IDENTITY, "seated, tick {tick}");
                    let own = Quat::from_yaw_mdeg(rows[&s][4]).unwrap();
                    ahead(turn.then(own).unwrap(), Vec3::new(0, 0, 1_000_000))
                }
                None => ahead(pose.orientation, Vec3::new(1_000_000, 0, 0)),
            };
            out.push(Turn {
                tick: *tick,
                seat: pose.frame.slot,
                out: facing,
            });
        }
    }
    out
}

/// The hands of each `souls:point` record of `body` in the log, in order.
fn point_hands(dir: &Path, body: Id) -> Vec<String> {
    let text = |v: &Value| match v {
        Value::Text(n) => n.as_str().to_owned(),
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        v => panic!("not text: {v:?}"),
    };
    let mut hands = Vec::new();
    for p in parts(dir) {
        for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            let Some(Value::Map(r)) = ev.fields.get(&3) else {
                continue;
            };
            // A record with field 9 tells how a move already recorded ended.
            if ev.name.as_str() != "souls:form-move"
                || ev.fields.get(&2) != Some(&body.to_value())
                || r.get(&2).map(text).as_deref() != Some("souls:point")
                || r.contains_key(&9)
            {
                continue;
            }
            let Some(Value::Array(limbs)) = r.get(&4) else {
                panic!("limbs: {r:?}")
            };
            hands.extend(
                limbs
                    .iter()
                    .map(text)
                    .filter(|l| l.starts_with("souls:hand")),
            );
        }
    }
    hands
}

/// How far `r` is turned from facing the middle of `thing` out of its seat `seat`, degrees.
fn off(tree: &Tree, thing: Id, seat: u64, r: &Turn) -> f64 {
    let (turn, rows) = seats(tree, thing);
    let at = &rows[&seat];
    let [x, z] = level(turn.rotate(Vec3::new(-at[1], 0, -at[3])).unwrap());
    (r.out[0] * x + r.out[1] * z)
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

#[test]
fn i9310_a_sitter_faces_its_things_middle_from_sitting_down_to_standing_up() {
    let text = world();
    let im = import_eden::load(&text).expect("the world loads");
    let lineage = im.nodes["world"].scope();
    let (table, drums) = (im.nodes["card_table"], im.nodes["drum_kit"]);
    let tmp: PathBuf = std::env::temp_dir().join(format!("seat-turns-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let facts = tmp.join("facts.json");
    std::fs::write(&facts, &text).unwrap();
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

    let served = serve(&dir);
    let mut souls: Vec<Client> = (1..=5)
        .map(|n| {
            let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
            let mut c = Client(s, Id::new(Scope([0xc1; 16]), n).unwrap(), 0, lineage);
            c.done(JOIN, None);
            c
        })
        .collect();
    let born = bodies(&dir);
    assert_eq!(born.len(), 5, "five bodies");
    let (players, drummer) = souls.split_at_mut(4);
    for p in players.iter_mut() {
        p.done("eden:sit_in", Some(table));
    }
    drummer[0].done("eden:play", Some(drums));
    let toward = Value::Array(vec![Value::Bytes(b"toward".to_vec()), table.to_value()]);
    drummer[0].done_with(
        "eden:point",
        Some(born[4]),
        BTreeMap::from([(1, Value::Array(vec![toward]))]),
    );
    for p in players.iter_mut() {
        p.done("eden:leave", Some(table));
    }
    drummer[0].done("eden:stop", Some(drums));
    drop(souls);
    drop(served);

    let (mut taken, mut wrong) = (Vec::new(), Vec::new());
    for (k, &body) in born.iter().enumerate() {
        let (what, thing) = if k < 4 {
            ("table", table)
        } else {
            ("drums", drums)
        };
        let rows = turns(&dir, &im.tree, thing, body);
        let seat = rows.iter().find_map(|r| r.seat).expect("it sat");
        let (down, up) = (
            rows.iter().position(|r| r.seat.is_some()).unwrap(),
            rows.iter().rposition(|r| r.seat.is_some()).unwrap(),
        );
        assert!(
            down > 0 && up + 1 < rows.len(),
            "rows on its way down and up: {down} of {}, seated to {up}",
            rows.len()
        );
        let furthest = |rows: &[Turn]| {
            rows.iter()
                .map(|r| (off(&im.tree, thing, seat, r), r.tick))
                .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
        };
        for (when, part) in [
            ("sitting down", &rows[..down]),
            ("seated", &rows[down..=up]),
            ("standing up", &rows[up + 1..]),
        ] {
            let (deg, tick) = furthest(part);
            println!(
                "{what}, seat {seat}, {when}: {} rows, at most {deg:.2} degrees off (tick {tick})",
                part.len()
            );
            if deg > 0.1 {
                wrong.push(format!("{what}, seat {seat}, {when}: {deg:.1} degrees off"));
            }
        }
        taken.push((what, seat));
    }
    taken.sort_unstable();
    assert_eq!(
        taken,
        [
            ("drums", 1),
            ("table", 1),
            ("table", 2),
            ("table", 3),
            ("table", 4)
        ],
        "every seat was sat in"
    );
    let hands = point_hands(&dir, born[4]);
    println!("the drummer's point at the table, to its right: {hands:?}");
    if hands != ["souls:hand-right"] {
        wrong.push(format!("the drummer points to its right with {hands:?}"));
    }
    assert!(
        wrong.is_empty(),
        "turned from the middle:\n{}",
        wrong.join("\n")
    );
    let _ = std::fs::remove_dir_all(&tmp);
}
