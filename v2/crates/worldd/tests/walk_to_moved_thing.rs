//! #8513: a walk to a thing by its identity goes to where the thing is now, and its end says how far from there it is.
//!
//! N2's test world, served by `worldd serve` from `worldd seed` with the library's entries: two tables 24 m apart on the
//! open square, a cup on the first, and a second cup on a third table that nobody moves (the control). Two Souls act
//! through the world's socket. Every reading is from the world's log: the cup's parent and pose, where the body stood
//! as its walk ended (`souls:move-ended`, fields 3 and 4), and the distance the Soul is told (field 7). No mind runs.
//!
//! `cargo test -p worldd --test walk_to_moved_thing -- --nocapture` from `v2/`.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use replica::effects::{Actor, Body, Change, TransferRec, read_id};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::Vec3;
use replica::rules::json::{self, Value as Json};
use worldd::answers::{self, JOIN, MOVE_ENDED};

/// #8497: a cup carried into Chiba stands on its projector table's real tops (needs the Mars facts).
#[path = "walk_to_moved_thing/projector_table.rs"]
mod projector_table;

mod body_steps;
use body_steps::{flat, in_world, parts, rows};
use testkit::world_child;
use world_child::SpawnWorld;

/// How near a thing on a table a done walk to it ends, µm: half the table (0.385 m), a body's room and the spot
/// table's pitch, with another body's room beside.
const NEAR: i64 = 1_600_000;

/// The world's end of the gateway's socket, as one Soul: its socket, id, last sequence and the world's lineage.
struct Client(UnixStream, Id, u64, Scope);

impl Client {
    fn act(
        &mut self,
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) -> Result<Vec<u64>, String> {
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
        self.0
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        self.0.write_all(&bytes).unwrap();
    }

    fn answer(&mut self, verb: &str) -> Result<Vec<u64>, String> {
        // A progress answer (kind 3 with the µs left) comes before the act's own answer: read past.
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
            if !matches!(
                (a.get(&3), a.get(&answers::LEFT)),
                (Some(Value::Uint(3)), Some(Value::Uint(_)))
            ) {
                break a;
            }
        };
        let answer = match (a.get(&3), a.get(&5), a.get(&4)) {
            (Some(Value::Uint(1)), Some(Value::Array(e)), _) => Ok(e
                .iter()
                .map(|v| if let Value::Uint(n) = v { *n } else { 0 })
                .collect()),
            (Some(Value::Uint(2)), _, Some(Value::Text(t))) => {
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

    /// `verb`, done.
    fn done(&mut self, verb: &str, target: Id, parameters: BTreeMap<u64, Value>) {
        let done = self.act(verb, Some(target), parameters);
        assert!(done.is_ok(), "{verb}: {done:?}");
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
    print!("serve: {line}");
    // The world's stdout stays read: with the pipe closed, its next line would panic the thread that wrote it.
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

/// Soul `n` on the world's socket in `dir`, its last sequence `seq`.
fn connect(dir: &Path, n: u64, seq: u64, lineage: Scope) -> Client {
    let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
    Client(s, Id::new(Scope([0xc1; 16]), n).unwrap(), seq, lineage)
}

/// What the world's log says of `node` now: its parent and its place in its parent's frame, µm, from its create
/// through every move after it.
fn placed(dir: &Path, node: Id) -> (Id, Vec3) {
    let mut at = None;
    for p in parts(dir) {
        for e in p.effects {
            match e.body {
                Body::Changes(cs) => {
                    for c in cs {
                        match c.change {
                            Change::Create { node: n, pose, .. }
                            | Change::Reparent { node: n, pose, .. }
                                if n == node =>
                            {
                                at = Some((pose.frame.node, pose.position));
                            }
                            _ => {}
                        }
                    }
                }
                Body::Transfer(TransferRec::Leave { node: n, pose, .. }) if n == node => {
                    at = Some((pose.frame.node, pose.position));
                }
                _ => {}
            }
        }
    }
    at.expect("the node is in the log")
}

/// The bodies the log creates, in order (the world is seeded with none): each Soul's, in the order they joined.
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

/// A point on the open ground, the world's frame, mm, as a walk's argument.
fn ground_point(x: i64, z: i64) -> BTreeMap<u64, Value> {
    let int =
        |v: i64| u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint);
    BTreeMap::from([(
        1,
        Value::Array(vec![int(x * 1_000), int(0), int(z * 1_000)]),
    )])
}

/// The tables' middles and the cups, the world's frame, mm: the cup starts on `FIRST`; the control stays on `STILL`.
const FIRST: (i64, i64) = (-8_000, 31_000);
const SECOND: (i64, i64) = (16_000, 31_000);
const STILL: (i64, i64) = (4_000, 18_000);
/// A box of its own, 84 mm high, for a thing as low as the cup: its take is written through the walkers' map (it has a
/// box), its set-down is not (it is walked over).
const LOW_BOX: &str = r#", "solids": [[0, 0, 45, 42, 0, 0, 84, 0, 0]]"#;
/// A chair on the square: a thing that offers a place, unlike the cup.
const CHAIR: (i64, i64) = (-12_000, 24_000);
/// A cup with the same low box that stands on the open ground from the start, and nobody moves.
const LOW_STILL: (i64, i64) = (4_000, 34_000);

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
    let table = |id: &str, (x, z): (i64, i64)| {
        json::parse(&format!(
            r#"{{"id": "{id}", "def": "core-table@1", "ref": "core-table@1", "parent": null,
                "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "{id}",
                "solids": [[0, 0, 585, 385, 0, 0, 735, 0, 0]]}}"#
        ))
        .unwrap()
    };
    let cup = |id: &str, on: &str, x: i64, solids: &str| {
        json::parse(&format!(
            r#"{{"id": "{id}", "def": "core-cup@1", "ref": "core-cup@1", "parent": "{on}",
                "pose": [{x}, 735, 0, 0], "scale_ppm": 1000000, "name": "{id}"{solids}}}"#
        ))
        .unwrap()
    };
    let (x, z) = CHAIR;
    let chair = json::parse(&format!(
        r#"{{"id": "chair", "def": "core-chair@1", "ref": "core-chair@1", "parent": null,
            "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "chair",
            "solids": [[0, -180, 200, 20, 0, 0, 900, 0, 0], [0, 0, 200, 200, 0, 400, 450, 0, 0]]}}"#
    ))
    .unwrap();
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.extend(["table", "cup", "chair"].map(kind)),
            ("things", Json::Arr(a)) => {
                a.push(table("first", FIRST));
                a.push(table("second", SECOND));
                a.push(table("still", STILL));
                a.push(cup("cup", "first", 0, ""));
                a.push(cup("boxed", "first", 300, LOW_BOX));
                a.push(cup("control", "still", 0, ""));
                a.push(chair.clone());
                // A carrier on the first table with a cup on it: only the carrier is ever moved (#8812).
                a.push(cup("carrier", "first", -300, ""));
                a.push(cup("rider", "carrier", 0, ""));
                let (x, z) = LOW_STILL;
                a.push(
                    json::parse(&format!(
                        r#"{{"id": "low-still", "def": "core-cup@1", "ref": "core-cup@1", "parent": null,
                            "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000,
                            "name": "low-still"{LOW_BOX}}}"#
                    ))
                    .unwrap(),
                );
            }
            _ => {}
        }
    }
    f.to_json()
}

/// A walk's end as the world recorded it for `body`: how, where the body stood (the world's frame) and how far from
/// its target the Soul is told it is, mm.
#[derive(Debug)]
struct End {
    how: String,
    at: Vec3,
    told: Option<u64>,
}

/// The last `souls:move-ended` of `body` in the log.
fn last_end(dir: &Path, tree: &replica::tree::Tree, body: Id) -> End {
    let int = |v: &Value| match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a whole number"),
    };
    let mut last = None;
    for p in parts(dir) {
        for e in p.effects {
            for n in e.events.iter().flatten() {
                if n.name.as_str() != MOVE_ENDED
                    || n.fields.get(&1).and_then(|v| read_id(v).ok()) != Some(body)
                {
                    continue;
                }
                let (Some(Value::Array(at)), Some(node)) = (n.fields.get(&3), n.fields.get(&4))
                else {
                    panic!("where the body stood")
                };
                let at = Vec3::new(int(&at[0]), int(&at[1]), int(&at[2]));
                last = Some(End {
                    how: match n.fields.get(&2) {
                        Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                        _ => String::new(),
                    },
                    at: in_world(tree, read_id(node).unwrap(), at).expect("on the ground"),
                    told: match n.fields.get(&7) {
                        Some(Value::Uint(mm)) => Some(*mm),
                        _ => None,
                    },
                });
            }
        }
    }
    last.expect("a walk's end in the log")
}

/// One served world, its two Souls joined, and the seeded tree.
struct Run {
    dir: PathBuf,
    im: import_eden::Import,
    a: Client,
    b: Client,
    me: Id,
    other: Id,
    _served: Served,
}

impl Run {
    fn open(name: &str) -> Run {
        Run::of(name, &world(), "0,26")
    }

    /// The world of facts `text`, its Souls born at `born` (m).
    fn of(name: &str, text: &str, born: &str) -> Run {
        let im = import_eden::load(text).expect("the world loads");
        let lineage = im.nodes["world"].scope();
        let base =
            std::env::var_os("MOVED_PLACES_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let tmp = base.join(format!("walk-moved-{name}-{}", std::process::id()));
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
            .args(["--souls", "0", "--at", born])
            .output()
            .unwrap();
        assert!(
            seeded.status.success(),
            "seed: {}",
            String::from_utf8_lossy(&seeded.stderr)
        );
        let served = serve(&dir);
        let mut a = connect(&dir, 1, 0, lineage);
        a.act(JOIN, None, BTreeMap::new())
            .expect("born by the entry");
        let mut b = connect(&dir, 2, 0, lineage);
        b.act(JOIN, None, BTreeMap::new())
            .expect("born by the entry");
        let born = bodies(&dir);
        assert_eq!(born.len(), 2, "two bodies");
        Run {
            dir,
            im,
            a,
            b,
            me: born[0],
            other: born[1],
            _served: served,
        }
    }

    fn id(&self, name: &str) -> Id {
        self.im.nodes[name]
    }

    /// Where the log has `thing` now: its parent and its place in the world's frame.
    fn now(&self, thing: Id) -> (Id, Vec3) {
        let (parent, at) = placed(&self.dir, thing);
        let at = in_world(&self.im.tree, parent, at).expect("on a node of the seeded tree");
        (parent, at)
    }

    /// The last walk of `body`, to `thing`, ended done beside where the log has the thing now, and said so truly.
    fn arrived(&self, what: &str, body: Id, thing: Id) {
        let (parent, at) = self.now(thing);
        let end = last_end(&self.dir, &self.im.tree, body);
        let off = flat(end.at, at);
        println!("{what}: the thing on {parent:?} at {at:?}; {end:?}; {off} um from it");
        assert!(end.how.starts_with("done"), "{what}: {end:?}");
        assert!(off < NEAR, "{what}: done {off} um from the thing");
        let told = end.told.expect("a distance is told") as i64;
        assert!(
            (told * 1_000 - off).abs() < 100_000,
            "{what}: told {told} mm, stood {off} um away"
        );
    }

    /// The first Soul takes `thing` and puts it on the second table, by ordinary acts.
    fn carry_to_second(&mut self, thing: &str) {
        let (cup, second) = (self.id(thing), self.id("second"));
        self.a.done("eden:walk", cup, BTreeMap::new());
        self.a.done("eden:take", cup, BTreeMap::new());
        assert_eq!(placed(&self.dir, cup).0, self.me, "in the body's hand");
        self.a.done("eden:walk", second, BTreeMap::new());
        let on = BTreeMap::from([
            (1, Value::Text(Name::new("place:on").unwrap())),
            (2, second.to_value()),
        ]);
        self.a.done("hands:set-down", cup, on);
        assert_eq!(self.now(cup).0, second, "on the second table");
    }
}

/// The case of the issue: a walk to the cup before and after it is carried 24 m to another table, with a cup nobody
/// moves as the control, walked to before and after as well.
#[test]
fn a_walk_to_a_carried_thing_ends_where_it_now_stands() {
    let mut r = Run::open("carried");
    let (cup, control, ground) = (r.id("cup"), r.id("control"), r.id("ground"));
    r.b.done("eden:walk", cup, BTreeMap::new());
    r.arrived("before", r.other, cup);
    r.b.done("eden:walk", control, BTreeMap::new());
    r.arrived("the control, before", r.other, control);
    r.carry_to_second("cup");
    r.a.done("eden:walk", ground, ground_point(16_000, 22_000));
    r.b.done("eden:walk", control, BTreeMap::new());
    r.arrived("the control, after", r.other, control);
    r.b.done("eden:walk", cup, BTreeMap::new());
    r.arrived("after", r.other, cup);
}

/// The same for a low thing with a box of its own: the walkers' map hears of its take and never of its set-down.
#[test]
fn a_walk_to_a_carried_low_thing_with_a_box_ends_where_it_now_stands() {
    let mut r = Run::open("boxed");
    let (boxed, ground) = (r.id("boxed"), r.id("ground"));
    r.b.done("eden:walk", boxed, BTreeMap::new());
    r.arrived("boxed, before", r.other, boxed);
    r.carry_to_second("boxed");
    r.a.done("eden:walk", ground, ground_point(16_000, 22_000));
    r.b.done("eden:walk", ground, ground_point(0, 22_000));
    r.b.done("eden:walk", boxed, BTreeMap::new());
    r.arrived("boxed, after", r.other, boxed);
}

/// An occupied approach: the first Soul stays where it put the cup down, at the table; the second's walk to the cup
/// ends beside the cup all the same, and says how far from it it stands.
#[test]
fn a_walk_to_a_carried_thing_with_its_approach_occupied_ends_beside_it() {
    let mut r = Run::open("occupied");
    let cup = r.id("cup");
    r.carry_to_second("cup");
    r.b.done("eden:walk", cup, BTreeMap::new());
    r.arrived("occupied", r.other, cup);
}

/// Moved after the walk was planned: the second Soul is on its way to the cup when the first takes it and carries it
/// off. Its walk is never answered done away from the cup.
#[test]
fn a_walk_to_a_thing_taken_while_it_walks_is_not_done_where_the_thing_was() {
    let mut r = Run::open("taken");
    let (cup, second, ground) = (r.id("cup"), r.id("second"), r.id("ground"));
    r.a.done("eden:walk", cup, BTreeMap::new());
    r.b.done("eden:walk", ground, ground_point(14_000, 22_000));
    r.b.send("eden:walk", Some(cup), BTreeMap::new());
    r.a.done("eden:take", cup, BTreeMap::new());
    r.a.done("eden:walk", second, BTreeMap::new());
    let on = BTreeMap::from([
        (1, Value::Text(Name::new("place:on").unwrap())),
        (2, second.to_value()),
    ]);
    r.a.done("hands:set-down", cup, on);
    let answer = r.b.answer("eden:walk");
    let (_, at) = r.now(cup);
    let end = last_end(&r.dir, &r.im.tree, r.other);
    let off = flat(end.at, at);
    println!("taken on the way: {answer:?}; {end:?}; {off} um from the thing");
    assert!(
        answer.is_err() || off < NEAR,
        "done {off} um from the thing: {end:?}"
    );
}

/// Held: the first Soul took `thing` by `take` and stands with it at the second table, more than 20 m from where it
/// was. The second's walk to the thing is never answered done away from the body that holds it.
fn held(name: &str, thing: &str, take: impl FnOnce(&mut Client, Id, Id)) {
    let mut r = Run::open(name);
    let (thing, second, ground) = (r.id(thing), r.id("second"), r.id("ground"));
    r.a.done("eden:walk", thing, BTreeMap::new());
    take(&mut r.a, r.me, thing);
    assert_eq!(placed(&r.dir, thing).0, r.me, "in the body's hands");
    r.a.done("eden:walk", second, BTreeMap::new());
    let holder = last_end(&r.dir, &r.im.tree, r.me).at;
    r.b.done("eden:walk", ground, ground_point(0, 22_000));
    let answer = r.b.act("eden:walk", Some(thing), BTreeMap::new());
    let end = last_end(&r.dir, &r.im.tree, r.other);
    let off = flat(end.at, holder);
    println!("{name}: {answer:?}; {end:?}; {off} um from the body that holds it");
    assert!(
        answer.is_err() || off < NEAR,
        "done {off} um from the body that holds the thing: {end:?}"
    );
}

/// A thing with no place of its own, in a hand.
#[test]
fn a_walk_to_a_thing_in_a_hand_is_not_done_where_the_thing_was() {
    held("held", "cup", |a, _, cup| {
        a.done("eden:take", cup, BTreeMap::new())
    });
}

/// A thing that offers a place (a seat), in two hands: its place is taken back while it is carried (#8726), so a walk
/// to it never goes to that place's old stand point.
#[test]
fn a_walk_to_a_thing_with_a_place_in_the_hands_is_not_done_where_the_thing_was() {
    held("held-place", "chair", |a, me, chair| {
        let thing = Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"thing".to_vec()),
            chair.to_value(),
        ])]);
        a.done("eden:pick_up", me, BTreeMap::from([(1, thing)]));
    });
}

/// Moved twice: carried to the second table, then on to the third. A walk to it ends at the third.
#[test]
fn a_walk_to_a_thing_carried_twice_ends_where_it_now_stands() {
    let mut r = Run::open("twice");
    let (cup, still, ground) = (r.id("cup"), r.id("still"), r.id("ground"));
    r.carry_to_second("cup");
    r.a.done("eden:walk", ground, ground_point(16_000, 24_000));
    r.a.done("eden:walk", cup, BTreeMap::new());
    r.arrived("the carrier, at the second table", r.me, cup);
    r.a.done("eden:take", cup, BTreeMap::new());
    r.a.done("eden:walk", still, BTreeMap::new());
    let on = BTreeMap::from([
        (1, Value::Text(Name::new("place:on").unwrap())),
        (2, still.to_value()),
    ]);
    r.a.done("hands:set-down", cup, on);
    assert_eq!(r.now(cup).0, still, "on the third table");
    r.a.done("eden:walk", ground, ground_point(10_000, 24_000));
    r.b.done("eden:walk", cup, BTreeMap::new());
    r.arrived("moved twice", r.other, cup);
}

/// A thing with a collision box, carried in two hands and set down on the open ground (its set-down is the one the
/// walking map may not hear of): a walk to it ends beside it, at the place it offers, and says truly how far it is. A
/// thing with a box and no place is the case after this one.
#[test]
fn a_walk_to_a_boxed_thing_set_down_on_open_ground_ends_beside_it() {
    let mut r = Run::open("boxed-ground");
    let (chair, ground, me) = (r.id("chair"), r.id("ground"), r.me);
    r.a.done("eden:walk", chair, BTreeMap::new());
    let thing = Value::Array(vec![Value::Array(vec![
        Value::Bytes(b"thing".to_vec()),
        chair.to_value(),
    ])]);
    r.a.done("eden:pick_up", me, BTreeMap::from([(1, thing)]));
    assert_eq!(placed(&r.dir, chair).0, me, "in the body's hands");
    r.a.done("eden:walk", ground, ground_point(10_000, 30_000));
    // Where the body stands: on the open ground, no table under it.
    let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
    r.a.done("hands:set-down", chair, here);
    let (parent, at) = r.now(chair);
    assert_eq!(parent, ground, "on the ground");
    r.a.done("eden:walk", ground, ground_point(10_000, 22_000));
    r.b.done("eden:walk", chair, BTreeMap::new());
    let end = last_end(&r.dir, &r.im.tree, r.other);
    let off = flat(end.at, at);
    println!("boxed, on the ground: the thing at {at:?}; {end:?}; {off} um from its origin");
    assert!(end.how.starts_with("done"), "{end:?}");
    // Its box is 200 mm each way from its origin, and a body is 280 mm wide: nearer than both, it stands in it.
    assert!(
        off >= 480_000,
        "inside the thing's box: {off} um from its origin"
    );
    assert!(off < NEAR, "done {off} um from the thing");
    let told = end.told.expect("a distance is told") as i64;
    assert!(
        (off - told * 1_000).abs() <= 300_000,
        "told {told} mm, stood {off} um from its origin (its shape is up to 283 mm nearer)"
    );
}

/// What the fix leaves as it was: a walk to a thing nobody moved, to a fixed place by a point, and to a body.
#[test]
fn a_walk_to_a_body_a_point_or_a_thing_nobody_moved_ends_as_before() {
    let mut r = Run::open("unchanged");
    let (control, ground) = (r.id("control"), r.id("ground"));
    r.b.done("eden:walk", control, BTreeMap::new());
    r.arrived("the control", r.other, control);
    r.a.done("eden:walk", ground, ground_point(8_000, 26_000));
    let stood = last_end(&r.dir, &r.im.tree, r.me);
    assert!(stood.how.starts_with("done"), "to a point: {stood:?}");
    let to = Vec3::new(8_000_000, 0, 26_000_000);
    assert!(flat(stood.at, to) < 100_000, "to a point: {stood:?}");
    let me = r.me;
    r.b.done("eden:walk", me, BTreeMap::new());
    let end = last_end(&r.dir, &r.im.tree, r.other);
    let off = flat(end.at, stood.at);
    println!("to a body: {end:?}; {off} um from it");
    assert!(
        end.how.starts_with("done") && off < NEAR,
        "to a body: {end:?}"
    );
    let told = end.told.expect("a distance is told") as i64;
    assert!(
        (told * 1_000 - off).abs() < 100_000,
        "told {told} mm, stood {off} um away"
    );
}

/// A restart in the middle of a walk to a carried thing: the world served again from its log, a walk to the thing
/// ends where the thing stands, and is never recorded done away from it.
#[test]
fn a_walk_to_a_carried_thing_across_a_restart_ends_where_it_now_stands() {
    let mut r = Run::open("restart");
    let (cup, ground) = (r.id("cup"), r.id("ground"));
    r.carry_to_second("cup");
    r.a.done("eden:walk", ground, ground_point(16_000, 22_000));
    r.b.done("eden:walk", ground, ground_point(-20_000, 22_000));
    // Where the walk to the thing starts from: the last end written before it.
    let from = last_end(&r.dir, &r.im.tree, r.other).at;
    r.b.send("eden:walk", Some(cup), BTreeMap::new());
    std::thread::sleep(Duration::from_secs(3));
    let Run {
        dir,
        im,
        a,
        b,
        me,
        other,
        _served,
    } = r;
    let (first, second, lineage) = (a.2, b.2, a.3);
    drop(a);
    drop(b);
    drop(_served);
    let served = serve(&dir);
    let mut r = Run {
        a: connect(&dir, 1, first, lineage),
        b: connect(&dir, 2, second, lineage),
        dir,
        im,
        me,
        other,
        _served: served,
    };
    let (_, at) = r.now(cup);
    let cut = last_end(&r.dir, &r.im.tree, r.other);
    println!("the last end in the log after the restart: {cut:?}");
    // The end of the walk before it, when the cut walk wrote none; an end of the cut walk is not `done` away from it.
    assert!(
        cut.at == from || !cut.how.starts_with("done") || flat(cut.at, at) < NEAR,
        "done away from the thing: {cut:?}"
    );
    r.b.done("eden:walk", cup, BTreeMap::new());
    r.arrived("after the restart", r.other, cup);
}

/// A thing argument of an act, by the argument's name.
fn thing(arg: &str, t: Id) -> BTreeMap<u64, Value> {
    BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(arg.as_bytes().to_vec()),
            t.to_value(),
        ])]),
    )])
}

impl Run {
    /// Where `body` stood last, the world's frame, as its rows in the log say.
    fn stood(&self, body: Id, things: &[Id]) -> Vec3 {
        rows(&self.dir, &self.im.tree, things, body)
            .last()
            .expect("the body has a row")
            .at
    }

    /// The middle of the table `name`, the world's frame.
    fn middle(&self, name: &str) -> Vec3 {
        in_world(&self.im.tree, self.id(name), Vec3::ZERO).expect("a seeded table")
    }
}

/// #8812: the thing an act is for stands on a thing that was carried off with it (the map hears of neither). An act
/// that walks to it ends where it now stands, not at the table it was carried from.
#[test]
fn i8812_an_act_walks_to_a_thing_whose_carrier_was_moved() {
    let mut r = Run::open("carrier");
    let (carrier, rider, ground) = (r.id("carrier"), r.id("rider"), r.id("ground"));
    r.carry_to_second("carrier");
    assert_eq!(placed(&r.dir, rider).0, carrier, "still on its carrier");
    r.a.done("eden:walk", ground, ground_point(16_000, 22_000));
    let (me, second) = (r.other, r.middle("second"));
    let went = r.b.act("eden:go_to", Some(me), thing("place", rider));
    let at = r.stood(me, &[]);
    println!(
        "go_to: {went:?}; at {at:?}, {} um from the second table",
        flat(at, second)
    );
    assert!(went.is_ok(), "{went:?}");
    assert!(
        flat(at, second) < NEAR,
        "at {at:?}, the thing at {second:?}"
    );
}

/// The same for an act that comes to the thing by itself before its hand reaches for it: taken from where it now is.
#[test]
fn i8812_a_take_comes_to_a_thing_whose_carrier_was_moved() {
    let mut r = Run::open("carrier-take");
    let (rider, ground) = (r.id("rider"), r.id("ground"));
    r.carry_to_second("carrier");
    r.a.done("eden:walk", ground, ground_point(16_000, 22_000));
    r.b.done("eden:walk", ground, ground_point(10_000, 26_000));
    let took = r.b.act("eden:take", Some(rider), BTreeMap::new());
    let (at, second) = (r.stood(r.other, &[]), r.middle("second"));
    println!(
        "take: {took:?}; at {at:?}, {} um from the second table",
        flat(at, second)
    );
    assert!(took.is_ok(), "{took:?}");
    assert_eq!(placed(&r.dir, rider).0, r.other, "in the taker's hand");
    assert!(flat(at, second) < NEAR, "at {at:?}");
}

/// Carried twice, its carrier with it: an act ends at the third table.
#[test]
fn i8812_an_act_walks_to_a_thing_whose_carrier_was_moved_twice() {
    let mut r = Run::open("carrier-twice");
    let (carrier, rider) = (r.id("carrier"), r.id("rider"));
    let (still, ground) = (r.id("still"), r.id("ground"));
    r.carry_to_second("carrier");
    r.a.done("eden:walk", carrier, BTreeMap::new());
    r.a.done("eden:take", carrier, BTreeMap::new());
    r.a.done("eden:walk", still, BTreeMap::new());
    let on = BTreeMap::from([
        (1, Value::Text(Name::new("place:on").unwrap())),
        (2, still.to_value()),
    ]);
    r.a.done("hands:set-down", carrier, on);
    assert_eq!(r.now(carrier).0, still, "on the third table");
    r.a.done("eden:walk", ground, ground_point(10_000, 24_000));
    let (me, third) = (r.other, r.middle("still"));
    let went = r.b.act("eden:go_to", Some(me), thing("place", rider));
    let at = r.stood(me, &[]);
    println!(
        "go_to, twice: {went:?}; at {at:?}, {} um from the third table",
        flat(at, third)
    );
    assert!(went.is_ok(), "{went:?}");
    assert!(flat(at, third) < NEAR, "at {at:?}");
}

/// A seat that was carried off: the act that sits in it goes to where it now stands.
#[test]
fn i8812_a_sit_goes_to_where_the_seat_now_stands() {
    let mut r = Run::open("seat");
    let (chair, ground, me) = (r.id("chair"), r.id("ground"), r.me);
    r.a.done("eden:walk", chair, BTreeMap::new());
    r.a.done("eden:pick_up", me, thing("thing", chair));
    r.a.done("eden:walk", ground, ground_point(10_000, 30_000));
    let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
    r.a.done("hands:set-down", chair, here);
    let (_, at) = r.now(chair);
    r.a.done("eden:walk", ground, ground_point(10_000, 22_000));
    let sat = r.b.act("eden:sit", Some(chair), BTreeMap::new());
    let body = r.stood(r.other, &[chair]);
    println!("sit: {sat:?}; the chair at {at:?}, the body at {body:?}");
    assert!(sat.is_ok(), "{sat:?}");
    assert!(
        flat(body, at) < 1_000_000,
        "sat {body:?}, the chair at {at:?}"
    );
}

/// #8812: a thing with a box lower than a step and no place of its own, set down on the open ground, beside one like
/// it that stood there from the start: a walk to either ends beside it, off its box, and says truly how far it is.
#[test]
fn i8812_a_walk_to_a_low_boxed_thing_on_open_ground_ends_beside_it() {
    let mut r = Run::open("low-ground");
    let (boxed, still, ground) = (r.id("boxed"), r.id("low-still"), r.id("ground"));
    r.a.done("eden:walk", boxed, BTreeMap::new());
    r.a.done("eden:take", boxed, BTreeMap::new());
    r.a.done("eden:walk", ground, ground_point(10_000, 30_000));
    let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
    r.a.done("hands:set-down", boxed, here);
    assert_eq!(r.now(boxed).0, ground, "on the ground");
    r.a.done("eden:walk", ground, ground_point(10_000, 22_000));
    let mut ends = Vec::new();
    for (what, t) in [("never moved", still), ("set down", boxed)] {
        r.b.done("eden:walk", t, BTreeMap::new());
        let (end, (_, at)) = (last_end(&r.dir, &r.im.tree, r.other), r.now(t));
        let off = flat(end.at, at);
        println!("low, {what}: the thing at {at:?}; {end:?}; {off} um from its middle");
        ends.push((what, end, off));
    }
    for (what, end, off) in ends {
        assert!(end.how.starts_with("done"), "{what}: {end:?}");
        // Its box is 45 mm by 42 mm each way, and a body is 280 mm wide: nearer than both, it stands on it.
        assert!(
            off >= 182_000,
            "{what}: on the thing, {off} um from its middle"
        );
        assert!(off < NEAR, "{what}: done {off} um from the thing");
        let told = end.told.expect("a distance is told") as i64;
        assert!(
            (off - told * 1_000).abs() <= 100_000,
            "{what}: told {told} mm, stood {off} um from its middle"
        );
    }
}

/// Every entry of the world's log everybody is sent, in order: those for everyone that touch nothing in a closed
/// container, by the rule the streams keep to (`worldd::closed::Inside`).
fn everybodys(r: &Run) -> Vec<replica::effects::Effect> {
    let entry = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/storage/crate.json"),
    )
    .unwrap();
    let closed =
        worldd::closed::Closed::of(&[("eden:crate".to_owned(), json::parse(&entry).unwrap())]);
    assert!(!closed.is_empty(), "the crate is a closed container");
    let mut inside = worldd::closed::Inside::new(&closed);
    inside.seed(&r.im.tree);
    parts(&r.dir)
        .into_iter()
        .flat_map(|p| p.effects)
        .filter(|e| {
            let hidden = inside.apply(e);
            !hidden && e.envelope.audience == replica::world_model::Audience::Everyone
        })
        .collect()
}

/// [`world`] with a crate on the square, a closed container shown to those who open it, holding a cup and `more`
/// things (their facts).
fn with_crate(more: &[&str]) -> String {
    let mut f = json::parse(&world()).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(
                json::parse(&format!(
                    r#"{{"ref": "core-crate@1", "hash": "{}", "name": "core:crate", "form": "point"}}"#,
                    replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/core-crate@1"))
                ))
                .unwrap(),
            ),
            ("things", Json::Arr(a)) => {
                a.push(
                    json::parse(
                        r#"{"id": "crate", "def": "core-crate@1", "ref": "core-crate@1", "parent": null,
                            "pose": [-4000, 0, 30000, 0], "world": [-4000, 0, 30000, 0], "scale_ppm": 1000000,
                            "name": "crate", "solids": [[0, 0, 285, 235, 0, 0, 570, 0, 0]]}"#,
                    )
                    .unwrap(),
                );
                a.push(
                    json::parse(
                        r#"{"id": "inside", "def": "core-cup@1", "ref": "core-cup@1", "parent": "crate",
                            "pose": [0, 100, 0, 0], "scale_ppm": 1000000, "name": "inside"}"#,
                    )
                    .unwrap(),
                );
                a.extend(more.iter().map(|t| json::parse(t).unwrap()));
            }
            _ => {}
        }
    }
    f.to_json()
}

/// How many walks of `body` the log has begun.
fn walks_begun(r: &Run, body: Id) -> usize {
    parts(&r.dir)
        .into_iter()
        .flat_map(|p| p.effects)
        .flat_map(|e| e.events.into_iter().flatten())
        .filter(|n| n.name.as_str() == answers::MOVE_STARTED)
        .filter(|n| n.fields.get(&1).and_then(|v| read_id(v).ok()) == Some(body))
        .count()
}

/// #8878, from #8882: a chair in a closed crate. A body sat on it would name the seat to everybody by its pose, so the
/// sit is refused before anything starts: to the Soul that opened the crate, which is told why, and to another, as a
/// chair not in the world. Neither walks, and neither answer says where the chair is.
#[test]
fn i8878_a_seat_hidden_in_a_crate_is_never_sat_on() {
    let chair = r#"{"id": "hidden-chair", "def": "core-chair@1", "ref": "core-chair@1", "parent": "crate",
        "pose": [0, 100, 0, 0], "scale_ppm": 1000000, "name": "hidden-chair"}"#;
    let mut r = Run::of("hidden-seat", &with_crate(&[chair]), "0,26");
    let (crate_, chair) = (r.id("crate"), r.id("hidden-chair"));
    r.a.done("eden:open", crate_, BTreeMap::new());
    let (me, other) = (r.me, r.other);
    let before = (walks_begun(&r, me), walks_begun(&r, other));
    let opened = r.a.act("eden:sit", Some(chair), BTreeMap::new());
    let not = r.b.act("eden:sit", Some(chair), BTreeMap::new());
    println!("#8878 sit on a hidden chair: the opener {opened:?}, another {not:?}");
    for (who, got, name) in [
        ("the opener", &opened, "place-out-of-sight"),
        ("another", &not, "thing-missing"),
    ] {
        let why = got.as_ref().expect_err(who);
        assert!(why.starts_with(name), "{who}: {why}");
        assert!(!why.contains(" mm"), "{who}: {why}");
    }
    assert_eq!(
        (walks_begun(&r, me), walks_begun(&r, other)),
        before,
        "nobody walks"
    );
}

/// [`with_crate`] with a wardrobe on the square beside the first table: a closed container whose doors shut out every
/// opener when a Soul hides in its place (`content/kinds/storage/wardrobe.json`).
fn with_wardrobe() -> String {
    let wardrobe = r#"{"id": "wardrobe", "def": "core-wardrobe@1", "ref": "core-wardrobe@1", "parent": null,
        "pose": [-8000, 0, 30000, 0], "world": [-8000, 0, 30000, 0], "scale_ppm": 1000000, "name": "wardrobe",
        "solids": [[0, 0, 575, 318, 0, 0, 1975, 0, 0]]}"#;
    let mut text = json::parse(&with_crate(&[wardrobe])).unwrap();
    let Json::Obj(top) = &mut text else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        if let ("kinds", Json::Arr(a)) = (k.as_str(), v) {
            a.push(
                json::parse(&format!(
                    r#"{{"ref": "core-wardrobe@1", "hash": "{}", "name": "core:wardrobe", "form": "point"}}"#,
                    replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/core-wardrobe@1"))
                ))
                .unwrap(),
            );
        }
    }
    text.to_json()
}

/// #8878: a Soul hidden in a closed wardrobe, which shuts out every opener, still acts on what it holds: its own copy
/// has the thing, so it is never answered as one not in the world.
#[test]
fn i8878_a_soul_hidden_in_a_wardrobe_still_has_what_it_holds() {
    let mut r = Run::of("hidden-holder", &with_wardrobe(), "0,26");
    let (wardrobe, cup) = (r.id("wardrobe"), r.id("cup"));
    r.a.done("eden:walk", cup, BTreeMap::new());
    r.a.done("eden:take", cup, BTreeMap::new());
    assert_eq!(placed(&r.dir, cup).0, r.me, "in the hand");
    r.a.done("eden:open", wardrobe, BTreeMap::new());
    r.a.done("eden:hide_in", wardrobe, BTreeMap::new());
    let sip = r.a.act("eden:sip", Some(cup), BTreeMap::new());
    println!("#8878 hidden in the wardrobe, a sip of its own cup: {sip:?}");
    assert!(
        !sip.as_ref().is_err_and(|e| e.starts_with("thing-missing")),
        "its own cup is in its copy: {sip:?}"
    );
}

/// What a Soul's view is sent of utterances, as `replica::speech::heard` reads each item.
type Heard = std::sync::Arc<std::sync::Mutex<Vec<replica::speech::Heard>>>;

/// Follows `body` on the world's view tier (`gateway.views`) as the gateway subscribes Soul `soul`: every utterance it
/// is sent, with its words when the Soul may read them.
fn hear(dir: &Path, soul: Id, body: Id) -> Heard {
    let mut s = UnixStream::connect(dir.join("gateway.views")).unwrap();
    let follow = Value::Map([(2, body.to_value())].into());
    let request = BTreeMap::from([
        (1, Value::Array(vec![follow])),
        (2, Value::Uint(replica::views::Level::Full.number())),
        (3, Value::Uint(1_000_000)),
    ]);
    let f = encode(&Value::Map(BTreeMap::from([
        (1, Value::Uint(1)),
        (2, Value::Map(request)),
        (3, Value::Array(vec![soul.to_value(), body.to_value()])),
    ])))
    .unwrap();
    s.write_all(&u32::try_from(f.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&f).unwrap();
    let got = Heard::default();
    let (out, (held, first)) = (std::sync::Arc::clone(&got), std::sync::mpsc::channel());
    std::thread::spawn(move || {
        let mut len = [0u8; 4];
        while s.read_exact(&mut len).is_ok() {
            let mut f = vec![0u8; u32::from_be_bytes(len) as usize];
            if s.read_exact(&mut f).is_err() {
                return;
            }
            let Value::Map(m) = decode(&f).unwrap().value else {
                panic!("a view frame")
            };
            assert!(!m.contains_key(&3), "subscribed: {m:?}");
            let _ = held.send(());
            if let Some(Value::Bytes(item)) = m.get(&2)
                && let Ok(Some(h)) = replica::speech::heard(item)
            {
                out.lock().unwrap().push(h);
            }
        }
    });
    first
        .recv_timeout(Duration::from_secs(60))
        .expect("the view is held");
    got
}

/// `words` said by `c`, a public say.
fn say(c: &mut Client, words: &str) {
    let w = Value::Map(
        [(
            worldd::words::WORDS,
            Value::Bytes(words.as_bytes().to_vec()),
        )]
        .into(),
    );
    let said = c.act("eden:say", None, BTreeMap::from([(1, w)]));
    assert!(said.is_ok(), "say {words:?}: {said:?}");
}

/// The copy of the line `words` a view was sent, once it is.
fn copy_of(seen: &Heard, words: &str, whose: &str) -> replica::speech::Heard {
    // A minute of 50 ms waits.
    for _ in 0..1_200 {
        let found = seen
            .lock()
            .unwrap()
            .iter()
            .find(|h| {
                h.words
                    .as_deref()
                    .is_some_and(|w| String::from_utf8_lossy(w) == words)
            })
            .cloned();
        if let Some(h) = found {
            return h;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{whose} is sent {words:?}");
}

/// The hider says `line`, then the opener says `mark`. A view is sent its utterances in the log's order, so once the
/// opener's view has its own copy of `mark` it has been sent anything of `line` it ever will be. The hider's own copy
/// of `line`, and the opener's (none when it was sent none).
fn exchange(
    r: &mut Run,
    its: &Heard,
    by: &Heard,
    line: &str,
    mark: &str,
) -> (replica::speech::Heard, Option<replica::speech::Heard>) {
    say(&mut r.a, line);
    say(&mut r.b, mark);
    let own = copy_of(its, line, "the hider's own view");
    copy_of(by, mark, "the opener's own view");
    assert_eq!(own.speaker, r.me, "said by the hider's body");
    let heard = by
        .lock()
        .unwrap()
        .iter()
        .find(|h| h.sequence == own.sequence)
        .cloned();
    (own, heard)
}

/// #8937, from #8861 (PR 8888): a Soul hidden in a closed wardrobe speaks. The opener opens the doors and stands
/// 2.9 m off; the hider hides in the wardrobe, which shuts the doors and drops every opener's link. While it is shut,
/// the opener's view is sent nothing of what the hider says, neither the entry nor its words; the hider's own view is
/// sent its line with its words, counting nobody else who heard it. Once it is open again, the opener hears it, and
/// once the opener shuts it again, no more. Each
/// line is checked through the view tier of a served world, as the gateway subscribes a Soul.
#[test]
fn i8937_a_soul_hidden_in_a_wardrobe_is_heard_by_nobody_near_until_it_is_opened() {
    let mut r = Run::of("hidden-say", &with_wardrobe(), "0,26");
    let (wardrobe, ground) = (r.id("wardrobe"), r.id("ground"));
    let soul = |n| Id::new(Scope([0xc1; 16]), n).unwrap();
    let its = hear(&r.dir, soul(1), r.me);
    let by = hear(&r.dir, soul(2), r.other);
    r.b.done("eden:open", wardrobe, BTreeMap::new());
    r.b.done("eden:walk", ground, ground_point(-6_500, 27_500));
    r.a.done("eden:walk", ground, ground_point(-9_500, 27_500));
    let words = |h: &replica::speech::Heard| {
        h.words
            .as_deref()
            .map(|w| String::from_utf8_lossy(w).into_owned())
    };
    let mut wrong = Vec::new();

    // The control: in the open, 3 m apart, the opener hears the line with its words.
    let line = "in the open, before hiding";
    let (own, heard) = exchange(&mut r, &its, &by, line, "the opener's first word");
    println!("in the open: the hider's copy {own:?}; the opener's {heard:?}");
    if heard.as_ref().and_then(words).as_deref() != Some(line) {
        wrong.push(format!(
            "in the open, the opener is not sent the line: {heard:?}"
        ));
    }
    if own.heard_by != Some(1) {
        wrong.push(format!(
            "in the open, the hider's copy counts {:?} others",
            own.heard_by
        ));
    }

    r.a.done("eden:hide_in", wardrobe, BTreeMap::new());
    assert_eq!(placed(&r.dir, r.me).0, wardrobe, "hidden in the wardrobe");
    let line = "from inside, the doors shut";
    let (own, heard) = exchange(&mut r, &its, &by, line, "the opener's second word");
    println!("shut: the hider's copy {own:?}; the opener's {heard:?}");
    if let Some(h) = &heard {
        wrong.push(format!(
            "shut, the opener is sent the line, words {:?}",
            words(h)
        ));
    }
    if words(&own).as_deref() != Some(line) {
        wrong.push(format!(
            "shut, the hider's own copy lacks its words: {own:?}"
        ));
    }
    if own.heard_by != Some(0) {
        wrong.push(format!(
            "shut, the hider's own copy counts {:?} others who heard it",
            own.heard_by
        ));
    }

    // The opener opens the doors again: it sees into the wardrobe, and hears the Soul in it.
    let opened = r.b.act("eden:open", Some(wardrobe), BTreeMap::new());
    println!("opened again: {opened:?}");
    match opened {
        Err(e) => wrong.push(format!("the opener cannot open the doors again: {e}")),
        Ok(_) => {
            let line = "from inside, the doors open";
            let (own, heard) = exchange(&mut r, &its, &by, line, "the opener's third word");
            println!("opened: the hider's copy {own:?}; the opener's {heard:?}");
            if heard.as_ref().and_then(words).as_deref() != Some(line) {
                wrong.push(format!(
                    "opened, with the hider still inside, the opener is not sent the line: {heard:?}"
                ));
            }
            if own.heard_by != Some(1) {
                wrong.push(format!(
                    "opened, the hider's copy counts {:?} others",
                    own.heard_by
                ));
            }
            // The opener shuts the doors on the hider: it looks in no more, and hears nothing again.
            r.b.done("eden:close", wardrobe, BTreeMap::new());
            let line = "from inside, shut in again";
            let (own, heard) = exchange(&mut r, &its, &by, line, "the opener's fourth word");
            println!("shut again: the hider's copy {own:?}; the opener's {heard:?}");
            if let Some(h) = &heard {
                wrong.push(format!(
                    "shut again, the opener is sent the line, words {:?}",
                    words(h)
                ));
            }
            if own.heard_by != Some(0) {
                wrong.push(format!(
                    "shut again, the hider's copy counts {:?} others",
                    own.heard_by
                ));
            }
        }
    }

    // The hider steps out: heard as in the open.
    r.a.done("eden:step_out", wardrobe, BTreeMap::new());
    assert_ne!(placed(&r.dir, r.me).0, wardrobe, "out of the wardrobe");
    let line = "stepped out again";
    let (own, heard) = exchange(&mut r, &its, &by, line, "the opener's last word");
    println!("stepped out: the hider's copy {own:?}; the opener's {heard:?}");
    if heard.as_ref().and_then(words).as_deref() != Some(line) {
        wrong.push(format!(
            "stepped out, the opener is not sent the line: {heard:?}"
        ));
    }
    if own.heard_by != Some(1) {
        wrong.push(format!(
            "stepped out, the hider's copy counts {:?} others",
            own.heard_by
        ));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// #8812: the Soul a closed container shows its contents to walks to a thing in it. No entry that another Soul is sent
/// names the thing or says how far from it the walk ended; that other Soul's own walk to it is refused as one to a
/// node that is not there. The same Soul's walk to a thing in the open names it and its distance, as ever.
#[test]
fn i8812_a_walk_to_a_hidden_thing_tells_nobody_else_of_it() {
    let mut r = Run::of("hidden", &with_crate(&[]), "0,26");
    let (crate_, inside, ground) = (r.id("crate"), r.id("inside"), r.id("ground"));
    r.a.done("eden:open", crate_, BTreeMap::new());
    r.a.done("eden:walk", ground, ground_point(2_000, 24_000));
    let before = everybodys(&r).len();
    let went = r.a.act("eden:walk", Some(inside), BTreeMap::new());
    let refused = r.b.act("eden:walk", Some(inside), BTreeMap::new());
    assert!(went.is_ok(), "the one it shows its contents to: {went:?}");
    assert!(
        refused
            .as_ref()
            .is_err_and(|e| e.starts_with("node-missing")),
        "{refused:?}"
    );
    let at = r.middle("crate");
    let told = everybodys(&r).split_off(before);
    let ends = |told: &[replica::effects::Effect], name: &str| -> Vec<BTreeMap<u64, Value>> {
        told.iter()
            .flat_map(|e| e.events.iter().flatten())
            .filter(|n| n.name.as_str() == name)
            .filter(|n| n.fields.get(&1).and_then(|v| read_id(v).ok()) == Some(r.me))
            .map(|n| n.fields.clone())
            .collect()
    };
    let (started, ended) = (ends(&told, answers::MOVE_STARTED), ends(&told, MOVE_ENDED));
    println!("the walk as everybody is told it: {started:?}, {ended:?}");
    assert_eq!(
        (started.len(), ended.len()),
        (1, 1),
        "its start and its end"
    );
    let stood = last_end(&r.dir, &r.im.tree, r.me).at;
    assert!(flat(stood, at) < NEAR, "it went there: {stood:?}, {at:?}");
    // The thing's id as any field of any entry would hold it.
    let id = encode(&inside.to_value()).unwrap();
    for e in &told {
        let bytes = encode(&e.to_value()).unwrap();
        assert!(
            !bytes.windows(id.len()).any(|w| w == id),
            "everybody is told of {inside:?}: {e:?}"
        );
    }
    assert!(!started[0].contains_key(&6), "{started:?}");
    assert!(!ended[0].contains_key(&7), "{ended:?}");
    // In the open: told as ever.
    let before = everybodys(&r).len();
    let still = r.id("still");
    r.a.done("eden:walk", still, BTreeMap::new());
    let told = everybodys(&r).split_off(before);
    assert_eq!(
        ends(&told, answers::MOVE_STARTED)[0].get(&6),
        Some(&still.to_value())
    );
    assert!(ends(&told, MOVE_ENDED)[0].contains_key(&7));
}

/// The runs the log has begun (`begun`) or ended for `body`: each one's number, the node its entry is on, and the
/// entry's place in the log.
fn runs_of(dir: &Path, body: Id, begun: bool) -> Vec<(u64, Id, u64)> {
    let event = ["souls:form-ended", "souls:form-started"][usize::from(begun)];
    let mut out = Vec::new();
    for e in parts(dir).into_iter().flat_map(|p| p.effects) {
        for n in e.events.iter().flatten() {
            if n.name.as_str() == event
                && n.fields.get(&2).and_then(|v| read_id(v).ok()) == Some(body)
                && let Some(Value::Uint(run)) = n.fields.get(&1)
            {
                out.push((*run, e.envelope.node, e.envelope.sequence));
            }
        }
    }
    out
}

/// The first Soul's act `verb` on `target`, and its leave of the world as soon as the act has begun: the run it was in.
fn leaves_in(r: &mut Run, verb: &str, target: Id, args: BTreeMap<u64, Value>) -> (u64, Id, u64) {
    let before = runs_of(&r.dir, r.me, true).len();
    r.a.send(verb, Some(target), args);
    // Ten seconds of 5 ms waits.
    let run = (0..2_000)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(5));
            runs_of(&r.dir, r.me, true).get(before).copied()
        })
        .expect("the act begins");
    r.a.send(answers::LEAVE, None, BTreeMap::new());
    let both = [r.a.answer("one of the two"), r.a.answer("the other")];
    assert_eq!(
        both.iter().filter(|a| a.is_ok()).count(),
        1,
        "the leave is taken, the act is not done: {both:?}"
    );
    run
}

/// Where the log removes `node`.
fn removed_at(dir: &Path, node: Id) -> u64 {
    let gone = |c: &replica::effects::ChangeRec| matches!(c.change, Change::Remove { node: n } if n == node);
    parts(dir)
        .into_iter()
        .flat_map(|p| p.effects)
        .find(|e| matches!(&e.body, Body::Changes(cs) if cs.iter().any(gone)))
        .expect("it is removed")
        .envelope
        .sequence
}

/// #9846: a Soul waves for a minute, an act on its own body and on no thing, and leaves the world in the middle of it.
/// The act's end is in the log, on the body, before the body goes.
#[test]
fn i9846_a_soul_that_leaves_as_it_waves_ends_its_wave() {
    let mut r = Run::of("gone-wave", &world(), "0,26");
    let long = vec![Value::Bytes(b"for".to_vec()), Value::Uint(60)];
    let args = BTreeMap::from([(1, Value::Array(vec![Value::Array(long)]))]);
    let me = r.me;
    let (run, on, _) = leaves_in(&mut r, "eden:wave", me, args);
    let ended = runs_of(&r.dir, me, false);
    let gone = removed_at(&r.dir, me);
    println!("#9846 run {run} on {on:?}, ended {ended:?}, the body removed at {gone}");
    assert_eq!(on, me, "an act on its own body");
    assert!(
        ended
            .iter()
            .any(|(n, at, seq)| *n == run && *at == me && *seq < gone),
        "ended before the body goes: {ended:?}"
    );
}

/// #9846: a Soul hidden in a wardrobe leaves the world in the middle of an act on the wardrobe. The act's end is in the
/// log before the body goes, and what everybody is sent is what the wardrobe's rule lets them have, to the last entry.
#[test]
fn i9846_a_soul_in_a_wardrobe_leaves_the_world_in_the_middle_of_an_act() {
    let mut r = Run::of("gone-inside", &with_wardrobe(), "0,26");
    let (wardrobe, me) = (r.id("wardrobe"), r.me);
    r.a.done("eden:open", wardrobe, BTreeMap::new());
    r.a.done("eden:hide_in", wardrobe, BTreeMap::new());
    assert_eq!(placed(&r.dir, me).0, wardrobe, "in the wardrobe");
    let since = parts(&r.dir).iter().map(|p| p.effects.len()).sum::<usize>();
    let (run, on, _) = leaves_in(&mut r, "eden:step_out", wardrobe, BTreeMap::new());
    assert_eq!(on, wardrobe);
    assert_eq!(placed(&r.dir, me).0, wardrobe, "still inside as it left");
    // The world runs on: whatever it still writes of the leave is written.
    let ground = r.id("ground");
    r.b.done("eden:walk", ground, ground_point(2_000, 24_000));
    let ended = runs_of(&r.dir, me, false);
    let gone = removed_at(&r.dir, me);
    println!("#9846 run {run}, ended {ended:?}, the body removed at {gone}");
    assert!(ended.iter().any(|(n, ..)| *n == run), "ended: {ended:?}");

    let file = "../../../content/kinds/storage/wardrobe.json";
    let entry = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    let kinds = [("eden:wardrobe".to_owned(), json::parse(&entry).unwrap())];
    let closed = worldd::closed::Closed::of(&kinds);
    assert!(!closed.is_empty(), "the wardrobe is a closed container");
    let mut inside = worldd::closed::Inside::new(&closed);
    inside.seed(&r.im.tree);
    let id = encode(&me.to_value()).unwrap();
    let mut told = Vec::new();
    for e in parts(&r.dir).into_iter().flat_map(|p| p.effects) {
        let about = inside.apply_about(&e);
        let all = e.envelope.audience == replica::world_model::Audience::Everyone;
        if about.is_some() || !all {
            continue;
        }
        let named = inside.named(&e, &[]);
        told.extend(inside.told(&e, &named, None));
    }
    let log = parts(&r.dir).into_iter().flat_map(|p| p.effects);
    let from = log.skip(since).map(|e| e.envelope.sequence).next().unwrap();
    let after: Vec<_> = told
        .iter()
        .filter(|e| e.envelope.sequence >= from)
        .collect();
    println!(
        "#9846 everybody is sent {} entries from then on",
        after.len()
    );
    assert!(!after.is_empty(), "the other Soul's walk, at least");
    let holds = |e: &replica::effects::Effect| {
        let bytes = encode(&e.to_value()).unwrap();
        bytes.windows(id.len()).any(|w| w == id)
    };
    let wrong: Vec<_> = after.iter().filter(|e| holds(e)).collect();
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}
