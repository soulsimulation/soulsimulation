//! #8886, served: a thing put `in` a place comes to rest on the place's own floor, and a reach between two floors
//! counts their heights. N2's test world with three raised decks of storey 0 (one 1.6 m up by steps, one 0.4 m up, and
//! one 2.4 m up by steps with open ground a body stands on beneath it, #8964)
//! (a building's upper floor is #8898's), served by `worldd serve` from `worldd seed`; the places are named by the world's creator
//! as the creator's client names them, under the open ground with the building and the storey (field 107). Two Souls
//! act through the world's socket. Every reading is from the world's log and its answers. No mind runs.
//!
//! `cargo test -p worldd --test setdown put_on_a_floor -- --nocapture` from `v2/`; a module of the set-down tests, so
//! it adds no test binary.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use replica::edit::wire::{VERB as EDIT, parameters};
use replica::edit::{Op, Ref, Spot};
use replica::effects::{Actor, Body, Change, TransferRec};
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::{Quat, Support, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::world_model::Audience;
use worldd::answers::{self, JOIN};

use crate::body_steps::{in_world, parts};
use crate::world_child::SpawnWorld;
use testworld::{BUILDING_WIDTH, STOREY};

/// A place's outline, and the building and storey it is in, as the creator's client writes them.
const OUTLINE: u64 = 11;
const PLACE_IN: u64 = 107;
/// The decks' middles, mm: each 6 by 8 m, its steps along +z.
const HIGH: [i64; 2] = [0, -8_000];
const LOW: [i64; 2] = [16_000, -8_000];
const HIGH_Y: i64 = 1_600;
const LOW_Y: i64 = 400;
/// A deck high enough to stand under (#8964), above a body's height, so the open ground beneath it is not cut.
const LOFT: [i64; 2] = [-16_000, -8_000];
const LOFT_Y: i64 = 2_400;
/// #9014: a deck 2.4 m up as the loft is, over ground that is level under it and rises past its east (+x) edge, 0.4 m a
/// metre from 1 m past it, to 2 m: its own terrain tile, [`SLOPE_TILE`], so no other deck's ground moves.
const SLOPE: [i64; 2] = [-70_000, 70_000];
/// The tile under [`SLOPE`]: x -80 to -60 m, z 60 to 80 m, in 1 m cells.
const SLOPE_TILE: [i64; 2] = [-4, 3];
/// #9034: two levels of one thing side by side (storey 0 at 0.3 m, west; storey 1 at 0.6 m, east, with steps).
const SPLIT: [i64; 2] = [16_000, 8_000];
const SPLIT_LO_Y: i64 = 300;
const SPLIT_HI_Y: i64 = 600;
/// Where the bowls lie, mm, one for each put, 0.6 m apart along x.
const BOWLS: i64 = 14;
const BOWLS_AT: [i64; 2] = [-4_000, 12_000];

/// One end of the gateway's socket: who acts, the last sequence, and the world's lineage.
pub(crate) struct Client(UnixStream, Actor, u64, Scope);

fn int(v: i64) -> Value {
    u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
}

impl Client {
    /// Asks for an act and does not wait for its answer: a follow has none until it ends.
    fn send(&mut self, verb: &str, target: Option<Id>, parameters: BTreeMap<u64, Value>) {
        self.2 += 1;
        let i = Intent {
            actor: self.1,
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

    pub(crate) fn act(
        &mut self,
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) -> Result<BTreeMap<u64, Value>, String> {
        self.send(verb, target, parameters);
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
            // Progress, before the act's own answer.
            if a.get(&3) != Some(&Value::Uint(3)) {
                break a;
            }
        };
        match (a.get(&3), a.get(&4)) {
            (Some(Value::Uint(1)), _) => Ok(a),
            (Some(Value::Uint(2)), Some(Value::Text(t))) => {
                let why = match a.get(&8) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    _ => "no words".to_owned(),
                };
                // #8833: its place to stand, the fact beside the words (field 9), when it carries one.
                let stand = a.get(&9).map(|v| {
                    replica::intents::Stand::from_value(v)
                        .unwrap_or_else(|| panic!("field 9 is a place to stand: {v:?}"))
                });
                STAND.with(|s| s.set(stand));
                Err(format!("{}: {why}", t.as_str()))
            }
            other => panic!("an answer: {other:?}"),
        }
    }

    /// Walks to `at` (mm, the frame of floor or ground `node`).
    pub(crate) fn walk(&mut self, node: Id, at: [i64; 3]) {
        let to = Value::Array(at.iter().map(|v| int(v * 1_000)).collect());
        let walked = self.act("eden:walk", Some(node), BTreeMap::from([(1, to)]));
        walked.unwrap_or_else(|e| panic!("walk to {at:?}: {e}"));
    }
}

/// A served world; ended when dropped.
pub(crate) struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(crate) fn serve(dir: &Path) -> Served {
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
    assert!(line.contains("listening "), "the world listens");
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

pub(crate) fn connect(dir: &Path, actor: Actor, lineage: Scope) -> Client {
    let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
    Client(s, actor, 0, lineage)
}

/// What the log says of `node` now: its parent and its point in the parent's frame, µm.
fn placed(dir: &Path, node: Id) -> Option<(Id, Vec3)> {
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
    at
}

/// The bodies the log creates, in the order their Souls joined.
pub(crate) fn bodies(dir: &Path) -> Vec<Id> {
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

/// A deck of storey 0 whose top is `y` mm up, with steps of 0.2 m down its +z side to the ground, as facts.
fn deck(id: &str, at: [i64; 2], y: i64) -> Json {
    deck_with(id, at, y, 700)
}

/// [`deck`] with steps `tread` mm deep.
fn deck_with(id: &str, [x, z]: [i64; 2], y: i64, tread: i64) -> Json {
    let mut floors = vec![format!(
        r#"{{"level":0,"y":{y},"polygon":[[-3000,-4000],[3000,-4000],[3000,4000],[-3000,4000]]}}"#
    )];
    for k in 1..y / 200 {
        let (top, z0) = (y - 200 * k, 4_000 + tread * (k - 1));
        floors.push(format!(
            r#"{{"level":0,"y":{top},"polygon":[[-1500,{z0}],[1500,{z0}],[1500,{z1}],[-1500,{z1}]]}}"#,
            z1 = z0 + tread
        ));
    }
    json::parse(&format!(
        r#"{{"id":"{id}","def":"core-platform@1","ref":"core-platform@1","parent":null,"pose":[{x},0,{z},0],
            "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}","solids":[],"floors":[{}]}}"#,
        floors.join(",")
    ))
    .unwrap()
}

/// #9034: a thing of two levels side by side, as facts: storey 0 (`SPLIT_LO_Y` up) its west half, storey 1
/// (`SPLIT_HI_Y` up) its east half, with steps of 0.2 m down storey 1's +z side to the ground.
fn split() -> Json {
    let [x, z] = SPLIT;
    let mut floors = vec![
        format!(
            r#"{{"level":0,"y":{SPLIT_LO_Y},"polygon":[[-3000,-4000],[0,-4000],[0,4000],[-3000,4000]]}}"#
        ),
        format!(
            r#"{{"level":1,"y":{SPLIT_HI_Y},"polygon":[[0,-4000],[3000,-4000],[3000,4000],[0,4000]]}}"#
        ),
    ];
    for k in 1..SPLIT_HI_Y / 200 {
        let (top, z0) = (SPLIT_HI_Y - 200 * k, 4_000 + 700 * (k - 1));
        floors.push(format!(
            r#"{{"level":1,"y":{top},"polygon":[[500,{z0}],[2500,{z0}],[2500,{z1}],[500,{z1}]]}}"#,
            z1 = z0 + 700
        ));
    }
    json::parse(&format!(
        r#"{{"id":"split","def":"core-platform@1","ref":"core-platform@1","parent":null,"pose":[{x},0,{z},0],
            "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"split","solids":[],"floors":[{}]}}"#,
        floors.join(",")
    ))
    .unwrap()
}

fn facts(slope: bool) -> String {
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", Json::Arr(a)) => a.extend(["platform", "bowl"].iter().zip(0u64..).map(|(k, n)| {
                json::parse(&format!(
                    r#"{{"ref":"core-{k}@1","hash":"{:064x}","name":"core:{k}","form":"point","layer":"solid","door":false,"mesh":false}}"#,
                    0x8886_0000 + n
                ))
                .unwrap()
            })),
            ("things", Json::Arr(a)) => {
                a.push(deck("high", HIGH, HIGH_Y));
                a.push(deck("low", LOW, LOW_Y));
                a.push(deck("loft", LOFT, LOFT_Y));
                a.push(split());
                if slope {
                    a.push(deck("slope", SLOPE, LOFT_Y));
                }
                let [x, z] = BOWLS_AT;
                a.extend((0..BOWLS).map(|n| {
                    let x = x + 600 * n;
                    json::parse(&format!(
                        r#"{{"id":"bowl_{n}","def":"core-bowl@1","ref":"core-bowl@1","parent":null,"pose":[{x},0,{z},0],
                            "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"bowl_{n}","solids":[[0,0,80,80,0,0,60,0,0]]}}"#
                    ))
                    .unwrap()
                }));
                // Crates, tall enough that each cuts the floor it stands on (two for the deck, three for #9034).
                a.extend((0..5).map(|n| {
                    let x = 5_000 + 1_000 * n;
                    json::parse(&format!(
                        r#"{{"id":"crate_{n}","def":"core-bowl@1","ref":"core-bowl@1","parent":null,"pose":[{x},0,{z},0],
                            "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"crate_{n}","solids":[[0,0,250,250,0,0,500,0,0]]}}"#
                    ))
                    .unwrap()
                }));
            }
            _ => {}
        }
    }
    // #9014: the slope's own terrain tile; the ground is level wherever there is none.
    if slope {
        top.push(("ground".into(), slope_ground()));
    }
    f.to_json()
}

/// The ground of [`SLOPE_TILE`]: 21 by 21 heights, mm, level at 0 to 1 m past the slope deck's east edge (x -66 m),
/// rising 0.4 m a metre to 2 m at x -61 m.
fn slope_ground() -> Json {
    let x0 = SLOPE_TILE[0] * 20;
    let mut heights = Vec::new();
    for _z in 0..=20 {
        for i in 0..=20i64 {
            let x = x0 + i;
            heights.extend(
                ((x + 66).clamp(0, 5) * 400)
                    .to_le_bytes()
                    .iter()
                    .take(4)
                    .copied(),
            );
        }
    }
    let [tx, tz] = SLOPE_TILE;
    json::parse(&format!(
        r#"{{"tileM":20,"tiles":[{{"tx":{tx},"tz":{tz},"heights":"{}","classes":"{}"}}]}}"#,
        b64(&heights),
        b64(&[0; 400])
    ))
    .unwrap()
}

/// Standard base64, as the facts carry terrain.
fn b64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (k, b)| n | u32::from(*b) << (16 - 8 * k));
        for k in 0..4 {
            out.push(if k <= c.len() {
                A[(n >> (18 - 6 * k) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

/// One served world, its creator and its two Souls.
struct Run {
    dir: PathBuf,
    im: import_eden::Import,
    god: Client,
    souls: [(Client, Id); 2],
    bowls: i64,
    _served: Served,
}

/// What a put came to: where the thing is in the world's frame, mm, and what it is in or on; or the refusal.
type Came = Result<(Id, [i64; 3]), String>;

impl Run {
    fn open(tag: &str) -> Run {
        Run::open_with(tag, false)
    }

    /// [`Run::open`], with the slope deck and its own ground tile when `slope` (#9014): a world with a terrain tile judges
    /// places off it otherwise, so only the test that needs it has it.
    fn open_with(tag: &str, slope: bool) -> Run {
        Run::of(tag, facts(slope))
    }

    /// One served world of these facts.
    fn of(tag: &str, text: String) -> Run {
        Run::sized(tag, text, "0,14", None)
    }

    /// [`Run::of`], its Souls born at `at` (`x,z`, m), with a catalogue of a body of the size class `class` and a
    /// standard one to wear.
    fn sized(tag: &str, text: String, at: &str, class: Option<&str>) -> Run {
        let im = import_eden::load(&text).expect("the facts load");
        let lineage = im.nodes["world"].scope();
        let d = std::env::temp_dir().join(format!("put-floor-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("facts.json"), &text).unwrap();
        let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
        let dir = d.join("w");
        let seeded = Command::new(env!("CARGO_BIN_EXE_worldd"))
            .args(["seed", "--facts"])
            .arg(d.join("facts.json"))
            .arg("--dir")
            .arg(&dir)
            .arg("--entries")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds"))
            .args(["--souls", "0", "--at", at, "--creator"])
            .arg(format!("{}-1", to_hex(&creator.scope().0)))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&seeded.stderr);
        assert!(seeded.status.success(), "seed: {said}");
        if let Some(class) = class {
            let body = |class: &str, hash: &str| {
                format!(
                    r#"{{"preset":"{class}","hash":"{}","size":"{class}","height":1750,"hover":0}}"#,
                    hash.repeat(32)
                )
            };
            let both = [body(class, "66"), body("standard", "67")].join(",");
            let all = format!(r#"{{"format":"souls/bodies/1","bodies":[{both}]}}"#);
            std::fs::write(dir.join("bodies.json"), all).unwrap();
        }
        let served = serve(&dir);
        let soul = |n| {
            let id = Id::new(Scope([0xc1; 16]), n).unwrap();
            let mut s = connect(&dir, Actor::Soul(id), lineage);
            s.act(JOIN, None, BTreeMap::new()).expect("born");
            let body = *bodies(&dir).last().expect("its body");
            (s, body)
        };
        Run {
            souls: [soul(1), soul(2)],
            god: connect(&dir, Actor::Creator(creator), lineage),
            dir,
            im,
            bowls: 0,
            _served: served,
        }
    }

    fn id(&self, name: &str) -> Id {
        self.im.nodes[name]
    }

    /// The creator names a place, 1.2 m square round `[x, z]` (mm, the world's frame), `within` a building's storey,
    /// every storey of it, or none.
    fn place(&mut self, [x, z]: [i64; 2], within: Option<(&str, Option<u64>)>) -> Id {
        let ring = [(-600, -600), (600, -600), (600, 600), (-600, 600)];
        let ring = ring.map(|(u, v)| Value::Array(vec![int(x + u), int(z + v)]));
        let mut fields = BTreeMap::from([(OUTLINE, Value::Array(ring.to_vec()))]);
        if let Some((of, level)) = within {
            let mut v = vec![self.id(of).to_value()];
            v.extend(level.map(Value::Uint));
            fields.insert(PLACE_IN, Value::Array(v));
        }
        let t = &self.im.tree;
        let kind = t.node(t.handle(self.id("ring.walkway")).unwrap()).unwrap();
        let op = Op::Place {
            name: 1,
            kind: kind.kind().clone(),
            parent: Ref::Node(self.id("ground")),
            at: Spot {
                slot: None,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields,
        };
        let had = self.made();
        self.god
            .act(EDIT, None, parameters(&[op]))
            .expect("the creator names a place");
        let now = self.made();
        *now.iter().find(|n| !had.contains(n)).expect("the place")
    }

    /// Every named place in the log.
    fn made(&self) -> Vec<Id> {
        let mut out = Vec::new();
        for p in parts(&self.dir) {
            for e in p.effects {
                if let Body::Changes(cs) = e.body {
                    for c in cs {
                        if let Change::Create { node, fields, .. } = c.change
                            && fields.contains_key(&OUTLINE)
                        {
                            out.push(node);
                        }
                    }
                }
            }
        }
        out
    }

    /// Soul `who` takes a bowl, stands at `at` (mm, the frame of `on`) and puts it by `word` of `anchor`.
    fn put(&mut self, who: usize, from: (&str, [i64; 3]), word: &str, anchor: Id) -> Came {
        let bowl = format!("bowl_{}", self.bowls);
        self.bowls += 1;
        self.put_named(who, &bowl, from, word, anchor)
    }

    /// [`Run::put`] of the thing named `name`.
    fn put_named(
        &mut self,
        who: usize,
        name: &str,
        (on, at): (&str, [i64; 3]),
        word: &str,
        anchor: Id,
    ) -> Came {
        let bowl = self.id(name);
        let on = self.id(on);
        let (soul, body) = &mut self.souls[who];
        let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
        let took = soul.act(
            "eden:pick_up",
            Some(*body),
            BTreeMap::from([(1, Value::Array(vec![thing]))]),
        );
        // A hand still full from an earlier refusal fails this row, not the run.
        took.map_err(|e| format!("no bowl in hand: {e}"))?;
        soul.walk(on, at);
        let place = Value::Text(Name::new(&format!("place:{word}")).unwrap());
        let words = BTreeMap::from([(1, place), (2, anchor.to_value())]);
        let said = soul.act("hands:set-down", Some(bowl), words);
        let (parent, p) = placed(&self.dir, bowl).expect("the bowl is in the log");
        if let Err(why) = said {
            assert_eq!(parent, *body, "refused, it stays in the hand");
            // Then down where the Soul stands, so its hands are free for the next put.
            let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
            let freed = soul.act("hands:set-down", Some(bowl), here);
            return Err(match freed {
                Ok(_) => why,
                Err(e) => format!("{why} (and set down here: {e})"),
            });
        }
        let w = in_world(&self.im.tree, parent, p).expect("on a seeded node");
        Ok((parent, [w.x / 1_000, w.y / 1_000, w.z / 1_000]))
    }
}

/// One put: what it is, the place, which Soul, where it stands (a node and a point there, mm), and what it should come to.
type Row = (&'static str, Id, usize, (&'static str, [i64; 3]), Want);

/// #9034: a [`Row`] that names the thing put.
type NamedRow = (
    &'static str,
    &'static str,
    Id,
    usize,
    (&'static str, [i64; 3]),
    Want,
);

/// What a put should come to.
enum Want {
    /// At rest on this node, its bottom this high, mm.
    On(&'static str, i64),
    /// Refused by this name.
    Refused(&'static str),
}

#[test]
fn i8886_a_put_in_a_place_rests_on_the_places_own_floor() {
    let mut r = Run::open("own");
    // #8898: a place on the test world's building's upper floor (storey 1), north of its corridor; in the building's
    // own frame, mm, as `i8898_set_down_here_in_a_turned_building_lands_where_the_soul_stands` stands.
    let in_building = |p: [i64; 3]| {
        let w = in_world(
            &r.im.tree,
            r.id("building"),
            Vec3::new(p[0] * 1_000, p[1] * 1_000, p[2] * 1_000),
        )
        .expect("the building is placed");
        [w.x / 1_000, w.z / 1_000]
    };
    let upstairs = in_building([500, STOREY, 3_500]);
    let upper = r.place(upstairs, Some(("building", Some(1))));
    let high = r.place([HIGH[0] + 2_300, HIGH[1]], Some(("high", Some(0))));
    // On the high deck 0.7 m in from its stepped edge, the steps 0.5 m off: the Soul on the ground beside the steps.
    let by_steps = r.place([HIGH[0] + 1_000, HIGH[1] + 3_300], Some(("high", Some(0))));
    let low = r.place([LOW[0] + 2_300, LOW[1]], Some(("low", Some(0))));
    let plain = r.place([0, 8_000], None);
    // Field 107 on a labelled part of a thing (#6450), a node with no floors: put in as a plain place is.
    let part = r.place([800, 8_000], Some(("bowl_13", None)));
    let off = |m: [i64; 2]| [m[0] + 3_500, 0, m[1]];
    use Want::{On, Refused};
    let rows: [Row; 9] = [
        (
            "a deck 1.6 m up, storey 0; the Soul on it",
            high,
            0,
            ("high/floor-0", [1_400, HIGH_Y, 0]),
            On("high/floor-0", HIGH_Y),
        ),
        (
            "the same; the Soul on the ground beside it",
            high,
            1,
            ("ground", off(HIGH)),
            Refused("out-of-reach"),
        ),
        (
            "the same deck by its steps; the Soul on the ground beside the steps",
            by_steps,
            1,
            ("ground", [HIGH[0] + 2_000, 0, HIGH[1] + 4_200]),
            Refused("out-of-reach"),
        ),
        (
            "a deck 0.4 m up, storey 0; the Soul on it",
            low,
            0,
            ("low/floor-0", [1_400, LOW_Y, 0]),
            On("low/floor-0", LOW_Y),
        ),
        (
            "the same; the Soul on the ground beside it",
            low,
            1,
            ("ground", off(LOW)),
            On("low/floor-0", LOW_Y),
        ),
        (
            "the open ground; the Soul on it",
            plain,
            0,
            ("ground", [0, 0, 9_000]),
            On("ground", 0),
        ),
        (
            "a place named on a part of a thing; the Soul on the ground",
            part,
            0,
            ("ground", [0, 0, 9_000]),
            On("ground", 0),
        ),
        (
            "a building's upper floor, storey 1; the Soul on it",
            upper,
            0,
            ("building/floor-1", [-900, STOREY, 3_500]),
            On("building/floor-1", STOREY),
        ),
        (
            "the same; the Soul in the room under it",
            upper,
            1,
            ("building/floor-0", [500, 0, 3_500]),
            Refused("out-of-reach"),
        ),
    ];
    let mut wrong = Vec::new();
    // #9034: the place to stand and the words of the refusal from the room under the upper floor, read as that row is
    // answered (not whatever the last refusal left).
    let mut under = None;
    for (what, place, who, from, want) in rows {
        STAND.with(|s| s.set(None));
        let came = r.put(who, from, "in", place);
        if place == upper && who == 1 {
            under = Some((STAND.with(std::cell::Cell::get), came.clone()));
        }
        let named = |id: Id| {
            let found = r.im.nodes.iter().find(|(_, n)| **n == id);
            found.map_or("another node", |(k, _)| k.as_str()).to_owned()
        };
        let said = match &came {
            Ok((on, at)) => format!("at rest on {} at {at:?} mm", named(*on)),
            Err(why) => format!("refused {why}"),
        };
        println!("#8886 | {what} | {said} |");
        let right = match (&want, &came) {
            (On(node, y), Ok((on, at))) => *on == r.id(node) && (at[1] - y).abs() <= 5,
            (Refused(name), Err(why)) => why.starts_with(name),
            _ => false,
        };
        if !right {
            wrong.push(format!("{what}: {said}"));
        }
    }
    // #8898: from the room under it, the place to stand for the upper floor's place is on that floor (the storey), as a
    // fact and in the words.
    let (s, came) = under.expect("the row from the room under the upper floor");
    println!("#8886 | the upper floor from the room under it: field 9 {s:?} |");
    match (s, &came) {
        (Some(s), Err(why))
            if s.on == r.id("building/floor-1")
                && why.ends_with(&format!("; next: {}, then ask again", s.clause(false))) => {}
        _ => wrong.push(format!(
            "from the room under the upper floor: field 9 {s:?}, {came:?}"
        )),
    }
    // Two crates put in one place on the deck: the first stands at the place's middle and cuts the deck there, and the
    // second still goes onto the deck, beside it, not refused for want of a floor.
    let one = r.place([HIGH[0] - 1_500, HIGH[1]], Some(("high", Some(0))));
    let mut rested = Vec::new();
    for name in ["crate_0", "crate_1"] {
        let came = r.put_named(0, name, ("high/floor-0", [-500, HIGH_Y, 0]), "in", one);
        println!("#8886 | two crates in one place on the deck: {name} | {came:?} |");
        match came {
            Ok((on, at)) if on == r.id("high/floor-0") && (at[1] - HIGH_Y).abs() <= 5 => {
                rested.push(at);
            }
            other => wrong.push(format!("{name} in one place on the deck: {other:?}")),
        }
    }
    // The first at the place's middle; the second on the deck beside it, clear of it (each 0.5 m across).
    let middle = [HIGH[0] - 1_500, HIGH_Y, HIGH[1]];
    match rested[..] {
        [a, b]
            if a == middle
                && a[1] == b[1]
                && (a[0] - b[0]).abs().max((a[2] - b[2]).abs()) >= 500 => {}
        _ => wrong.push(format!(
            "the crates at {rested:?}, the place's middle {middle:?}"
        )),
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// #9034, served: which floor a place's thing rests on.
///
/// - **Stacked floors, the middle taken.** A place over the building's two storeys naming the building but no storey:
///   a Soul in the room under puts a crate in it, then another. The first takes the middle of the lower floor; the
///   second still rests on the lower floor, the asker's own, beside the first, not on the floor above where the middle
///   is free (before #9034 the floor whose middle was free won, out of the Soul's reach).
/// - **Two levels side by side (the control).** A place on either level of `split`, naming no storey, rests on the
///   level under its middle whatever the asker's height: on the higher from the ground, on the lower from the higher.
/// - **At the place's own height.** A place on the high deck 0.1 m in from its stepped edge, a crate at its middle: a
///   bowl put in it rests on the deck, at the deck's height, never on a step's tread beside it.
#[test]
fn i9034_a_place_rests_its_thing_on_the_floor_under_it_nearest_the_asker_and_at_its_own_height() {
    let mut r = Run::open("floors");
    let in_building = |p: [i64; 3]| {
        let w = in_world(
            &r.im.tree,
            r.id("building"),
            Vec3::new(p[0] * 1_000, p[1] * 1_000, p[2] * 1_000),
        )
        .expect("the building is placed");
        [w.x / 1_000, w.z / 1_000]
    };
    let stacked = in_building([500, 0, 3_500]);
    let both = r.place(stacked, Some(("building", None)));
    let hi = r.place([SPLIT[0] + 2_300, SPLIT[1]], Some(("split", None)));
    let lo = r.place([SPLIT[0] - 700, SPLIT[1]], Some(("split", None)));
    let edge = r.place([HIGH[0] - 1_000, HIGH[1] + 3_900], Some(("high", Some(0))));
    use Want::{On, Refused};
    let rows: [NamedRow; 6] = [
        (
            "stacked floors, no storey named; the Soul in the room under: the first crate",
            "crate_2",
            both,
            1,
            ("building/floor-0", [-900, 0, 3_500]),
            On("building/floor-0", 0),
        ),
        (
            "the same, the middle taken: the second crate",
            "crate_3",
            both,
            1,
            ("building/floor-0", [-900, 0, 3_500]),
            On("building/floor-0", 0),
        ),
        (
            "two levels side by side, a place on the higher; the Soul on the ground beside it",
            "bowl_0",
            hi,
            0,
            ("ground", [SPLIT[0] + 3_500, 0, SPLIT[1]]),
            On("split/floor-1", SPLIT_HI_Y),
        ),
        (
            "the same levels, a place on the lower; the Soul on the higher",
            "bowl_1",
            lo,
            0,
            ("split/floor-1", [400, SPLIT_HI_Y, 0]),
            On("split/floor-0", SPLIT_LO_Y),
        ),
        (
            "the high deck by its stepped edge: a crate at the place's middle",
            "crate_4",
            edge,
            0,
            ("high/floor-0", [-1_000, HIGH_Y, 2_900]),
            On("high/floor-0", HIGH_Y),
        ),
        (
            "the same place, its middle taken: a bowl rests on the deck, not on a tread",
            "bowl_2",
            edge,
            0,
            ("high/floor-0", [-1_000, HIGH_Y, 2_900]),
            On("high/floor-0", HIGH_Y),
        ),
    ];
    let mut wrong = Vec::new();
    for (what, thing, place, who, from, want) in rows {
        let came = r.put_named(who, thing, from, "in", place);
        let named = |id: Id| {
            let found = r.im.nodes.iter().find(|(_, n)| **n == id);
            found.map_or("another node", |(k, _)| k.as_str()).to_owned()
        };
        let said = match &came {
            Ok((on, at)) => format!("at rest on {} at {at:?} mm", named(*on)),
            Err(why) => format!("refused {why}"),
        };
        println!("#9034 | {what} | {said} |");
        let right = match (&want, &came) {
            (On(node, y), Ok((on, at))) => *on == r.id(node) && (at[1] - y).abs() <= 5,
            (Refused(name), Err(why)) => why.starts_with(name),
            _ => false,
        };
        if !right {
            wrong.push(format!("{what}: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

thread_local! {
    /// #8833: the place to stand the last refusal carried, if it carried one.
    static STAND: std::cell::Cell<Option<replica::intents::Stand>> = const { std::cell::Cell::new(None) };
}

/// #8833: a put onto a deck 1.6 m up, asked from the ground beside it, is out of reach, and the place to stand for it
/// is on the deck. The refusal says so as a fact (the answer's field 9): the deck's floor, the point in that floor's
/// frame with its height, to ask again; its words say the same point and name the floor. Walked to as it stands (the
/// walk whose target is that node and whose point is that point), the same put is done, onto the deck.
#[test]
fn i8833_beside_a_deck_the_place_to_stand_is_a_fact_that_names_the_decks_floor() {
    let mut r = Run::open("stand");
    let high = r.place([HIGH[0] + 2_300, HIGH[1]], Some(("high", Some(0))));
    let (ground, deck, bowl) = (r.id("ground"), r.id("high/floor-0"), r.id("bowl_0"));
    let dir = r.dir.clone();
    let (soul, body) = &mut r.souls[1];
    let body = *body;
    let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
    soul.act(
        "eden:pick_up",
        Some(body),
        BTreeMap::from([(1, Value::Array(vec![thing]))]),
    )
    .expect("a bowl in hand");
    soul.walk(ground, [HIGH[0] + 3_500, 0, HIGH[1]]);
    let place = Value::Text(Name::new("place:in").unwrap());
    let words = BTreeMap::from([(1, place), (2, high.to_value())]);
    let put = |soul: &mut Client| soul.act("hands:set-down", Some(bowl), words.clone());
    let why = put(soul).expect_err("out of reach from the ground");
    let s = STAND
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| panic!("a place to stand as a fact: {why}"));
    println!("#8833 beside the deck: {why}; field 9 {s:?}");
    assert!(why.starts_with("out-of-reach"), "{why}");
    assert_eq!(
        (s.on, s.again),
        (deck, true),
        "on the deck's floor, to ask again"
    );
    assert!(
        (s.at[1] - HIGH_Y * 1_000).abs() <= 5_000,
        "at the deck's height: {s:?}"
    );
    assert!(
        why.ends_with(&format!("; next: {}, then ask again", s.clause(false))),
        "the words say the fact's own point and its floor: {why}"
    );
    // The fact, as it stands.
    let to = Value::Array(s.at.iter().map(|n| int(*n)).collect());
    soul.act("eden:walk", Some(s.on), BTreeMap::from([(1, to)]))
        .expect("walks to the place the fact names");
    let (on, _) = placed(&dir, body).expect("the body is in the log");
    assert_eq!(on, deck, "it stands on the deck");
    put(soul).expect("put down from the place named");
    let (parent, p) = placed(&dir, bowl).expect("the bowl is in the log");
    println!("#8833 put down on {parent:?} at {p:?}");
    assert_eq!(parent, deck, "the bowl is on the deck");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// #8964: a put in a place on the open ground under a deck 2.4 m up, asked from the deck, is out of reach. The place to
/// stand it names (field 9) is one a walk to it reaches: told to a body on the deck, a point on the ground under the
/// deck is walked to on the deck (the walk keeps the level nearest the walker's own, `View::level_under`), still out of
/// reach, and the same place was told again. Walked to as it stands, the body is on the open ground and the same put is
/// done there.
#[test]
fn i8964_from_a_deck_the_place_to_stand_on_the_ground_below_is_one_a_walk_reaches() {
    let mut r = Run::open("loft");
    // On the open ground under the loft, 0.3 m in from its west edge: the bowl rests on the ground there.
    let under = r.place([LOFT[0] - 2_700, LOFT[1]], None);
    let (ground, loft, bowl) = (r.id("ground"), r.id("loft/floor-0"), r.id("bowl_0"));
    let dir = r.dir.clone();
    let (soul, body) = &mut r.souls[0];
    let body = *body;
    let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
    soul.act(
        "eden:pick_up",
        Some(body),
        BTreeMap::from([(1, Value::Array(vec![thing]))]),
    )
    .expect("a bowl in hand");
    // On the loft, 0.7 m east of the place's middle across the plan, 2.4 m above it.
    soul.walk(loft, [-2_000, LOFT_Y, 0]);
    assert_eq!(
        placed(&dir, body).map(|p| p.0),
        Some(loft),
        "it stands on the loft"
    );
    let place = Value::Text(Name::new("place:in").unwrap());
    let words = BTreeMap::from([(1, place), (2, under.to_value())]);
    let put = |soul: &mut Client| soul.act("hands:set-down", Some(bowl), words.clone());
    let why = put(soul).expect_err("out of reach from the loft");
    let s = STAND
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| panic!("a place to stand as a fact: {why}"));
    println!("#8964 on the loft: {why}; field 9 {s:?}");
    assert!(why.starts_with("out-of-reach"), "{why}");
    assert_eq!(
        (s.on, s.again),
        (ground, true),
        "on the open ground, to ask again"
    );
    // The fact, as it stands: a walk to that node and point.
    let to = Value::Array(s.at.iter().map(|n| int(*n)).collect());
    soul.act("eden:walk", Some(s.on), BTreeMap::from([(1, to)]))
        .expect("walks to the place the fact names");
    let (on, at) = placed(&dir, body).expect("the body is in the log");
    println!("#8964 walked to the fact: on {on:?} at {at:?}");
    assert_eq!(
        on, ground,
        "the walk ends on the open ground, not on the loft over it"
    );
    let again = put(soul);
    let (parent, p) = placed(&dir, bowl).expect("the bowl is in the log");
    println!("#8964 put again: {again:?}; the bowl on {parent:?} at {p:?}");
    again.expect("put down from the place named");
    assert_eq!(parent, ground, "the bowl is on the open ground");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// #8898: a set-down `here` in the test world's building, which stands turned 33 degrees: on its upper floor, in the
/// room under that point, and on the open ground 1.5 m outside its north wall. Each lands where the Soul stands, on the
/// floor or ground it stands on. On main each was refused `setdown.no-room`: the free-place search read each of the
/// building's turned walls as the box square to the axes round it, and a long wall turned so covers the rooms
/// beside it and the ground outside it.
#[test]
fn i8898_set_down_here_in_a_turned_building_lands_where_the_soul_stands() {
    let mut r = Run::open("here-room");
    let building = r.id("building");
    // North of the upper corridor, between the stair hall's wall and the 1.5 m wall: a room upstairs; the north room
    // under it. In the building's own frame, mm.
    let (x, z) = (500, 3_500);
    let outside = in_world(
        &r.im.tree,
        building,
        Vec3::new(x * 1_000, 0, (BUILDING_WIDTH / 2 + 1_500) * 1_000),
    )
    .expect("the building is placed");
    let outside = [outside.x / 1_000, 0, outside.z / 1_000];
    let rows: [(&str, &str, [i64; 3]); 3] = [
        ("the upper floor", "building/floor-1", [x, STOREY, z]),
        ("the room under it", "building/floor-0", [x, 0, z]),
        ("the open ground outside the north wall", "ground", outside),
    ];
    let mut wrong = Vec::new();
    for (k, (what, on, at)) in rows.into_iter().enumerate() {
        let bowl = r.id(&format!("bowl_{k}"));
        let node = r.id(on);
        // The two Souls in turn, so a hand a refusal left full never stops the next row.
        let (soul, body) = &mut r.souls[k % 2];
        let body = *body;
        let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
        soul.act(
            "eden:pick_up",
            Some(body),
            BTreeMap::from([(1, Value::Array(vec![thing]))]),
        )
        .expect("a bowl in hand");
        soul.walk(node, at);
        let stood = placed(&r.dir, body).expect("the body is in the log");
        let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
        let said = soul.act("hands:set-down", Some(bowl), here);
        let (parent, p) = placed(&r.dir, bowl).expect("the bowl is in the log");
        println!(
            "#8898 {what}: the Soul on {:?}; {said:?}; the bowl on {parent:?} at {p:?}",
            stood.0
        );
        assert_eq!(stood.0, node, "{what}: the Soul stands on {on}");
        match said {
            Ok(_) if parent == node => {}
            Ok(_) => wrong.push(format!("{what}: on {parent:?}, not {on}")),
            Err(why) => wrong.push(format!("{what}: {why}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// #8992: a put in a place on the open ground deep under a deck 2.4 m up (its middle, 3 m in from the deck's nearest
/// edge), asked from the deck. Every point within reach of the place is under the deck, where a walk from the deck
/// stays on the deck, so none is one to stand at. The refusal's next step is to get down first, at a point a walk from
/// the deck does end on (field 9, on the open ground, past the deck's edge). Walked to as it stands, the body is on the
/// open ground; asked again from there, the put names a point within reach, and from that point it is done. On main
/// the first refusal named no point ("walk nearer to that place"), and no field 9.
#[test]
fn i8992_from_a_deck_a_place_deep_under_it_is_reached_by_getting_down_first() {
    let mut r = Run::open("loft-under");
    let under = r.place(LOFT, None);
    let (ground, loft, bowl) = (r.id("ground"), r.id("loft/floor-0"), r.id("bowl_0"));
    let dir = r.dir.clone();
    let (soul, body) = &mut r.souls[0];
    let body = *body;
    let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
    soul.act(
        "eden:pick_up",
        Some(body),
        BTreeMap::from([(1, Value::Array(vec![thing]))]),
    )
    .expect("a bowl in hand");
    // On the loft, over the place's middle.
    soul.walk(loft, [0, LOFT_Y, 0]);
    assert_eq!(
        placed(&dir, body).map(|p| p.0),
        Some(loft),
        "it stands on the loft"
    );
    let place = Value::Text(Name::new("place:in").unwrap());
    let words = BTreeMap::from([(1, place), (2, under.to_value())]);
    let put = |soul: &mut Client| soul.act("hands:set-down", Some(bowl), words.clone());
    let stand = || STAND.with(std::cell::Cell::get);
    let walk_to = |soul: &mut Client, s: replica::intents::Stand| {
        let to = Value::Array(s.at.iter().map(|n| int(*n)).collect());
        soul.act("eden:walk", Some(s.on), BTreeMap::from([(1, to)]))
            .expect("walks to the place the fact names");
        placed(&dir, body).expect("the body is in the log")
    };
    let why = put(soul).expect_err("out of reach from the loft");
    let s = stand().unwrap_or_else(|| panic!("a place to get down at as a fact: {why}"));
    println!("#8992 on the loft: {why}; field 9 {s:?}");
    assert!(why.starts_with("out-of-reach"), "{why}");
    assert!(
        why.contains("; next: get down first: stand at ("),
        "get down first, at the point: {why}"
    );
    assert_eq!(
        (s.on, s.again),
        (ground, true),
        "on the open ground, to ask again"
    );
    // At or past the loft's edge (the loft is 6 m by 8 m round its middle): not under it, where the walk stays on it.
    let [x, _, z] = s.at.map(|n| n / 1000);
    assert!(
        (x - LOFT[0]).abs() >= 3_000 || (z - LOFT[1]).abs() >= 4_000,
        "at or past the loft's edge: ({x}, {z}) mm"
    );
    let (on, at) = walk_to(soul, s);
    println!("#8992 got down: on {on:?} at {at:?}");
    assert_eq!(on, ground, "the walk ends on the open ground");
    let why = put(soul).expect_err("still out of reach from the loft's edge");
    let s = stand().unwrap_or_else(|| panic!("a place to stand as a fact: {why}"));
    println!("#8992 from the ground: {why}; field 9 {s:?}");
    assert!(!why.contains("get down"), "{why}");
    assert_eq!((s.on, s.again), (ground, true), "on the open ground");
    let (on, at) = walk_to(soul, s);
    println!("#8992 walked under the loft: on {on:?} at {at:?}");
    assert_eq!(on, ground, "under the loft, on the open ground");
    let done = put(soul);
    let (parent, p) = placed(&dir, bowl).expect("the bowl is in the log");
    println!("#8992 put: {done:?}; the bowl on {parent:?} at {p:?}");
    done.expect("put down from the place named");
    assert_eq!(parent, ground, "the bowl is on the open ground");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// #9014: "get down first" only from another level than the place's own. A place on the open ground under a deck 2.4 m
/// up, asked from the open ground 1.6 m up the slope east of it, 8 m from the place: the body stands on the place's own
/// ground, so it is told to walk nearer, never to get down (a walk from that high on the slope is judged by its height
/// and may end on the deck, so on main it was told to get down first, though it stands on the ground).
#[test]
fn i9014_from_the_ground_up_a_slope_a_place_under_a_deck_is_walked_nearer_to() {
    let mut r = Run::open_with("slope-under", true);
    let under = r.place(SLOPE, None);
    let (ground, bowl) = (r.id("ground"), r.id("bowl_0"));
    let dir = r.dir.clone();
    let (soul, body) = &mut r.souls[0];
    let body = *body;
    let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
    soul.act(
        "eden:pick_up",
        Some(body),
        BTreeMap::from([(1, Value::Array(vec![thing]))]),
    )
    .expect("a bowl in hand");
    soul.walk(ground, [SLOPE[0] + 8_000, 1_600, SLOPE[1]]);
    let (on, at) = placed(&dir, body).expect("the body is in the log");
    let w = in_world(&r.im.tree, on, at).expect("placed");
    println!("#9014 up the slope: on {on:?} at {w:?}");
    assert_eq!(on, ground, "it stands on the open ground");
    assert!(w.y > 1_200_000, "well up the slope: {w:?}");
    let place = Value::Text(Name::new("place:in").unwrap());
    let words = BTreeMap::from([(1, place), (2, under.to_value())]);
    let (soul, _) = &mut r.souls[0];
    let why = soul
        .act("hands:set-down", Some(bowl), words)
        .expect_err("out of reach from up the slope");
    let stand = STAND.with(std::cell::Cell::get);
    println!("#9014 from up the slope: {why}; field 9 {stand:?}");
    assert!(why.starts_with("out-of-reach"), "{why}");
    assert!(
        !why.contains("get down"),
        "never get down from the ground: {why}"
    );
    assert!(
        why.ends_with("; next: walk nearer to that place, then ask again"),
        "walk nearer: {why}"
    );
    assert_eq!(stand, None, "no place to stand as a fact");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// #11675, served: a walk to a point where a thing stands goes to the nearest place beside it on the same storey, and
/// its end says so: `walk.goal-moved`, how far from the point (field 7), the thing (field 9) and `thing` (field 10).
///
/// - **A counter in the open**: a crate on the open ground (before, refused `walk.no-ground-there`).
/// - **A table under a roof**: a crate in the building's lower storey, from outside and from the room (before, the
///   walk went to the floor above it, where the point is free).
/// - **A bed upstairs**: a crate on the upper floor, from that floor (before, the walk went down to the room under it).
#[test]
fn i11675_a_walk_to_where_a_thing_stands_ends_beside_it_on_the_same_storey() {
    let mut r = Run::open("beside");
    let in_building = |p: [i64; 3]| {
        let w = in_world(
            &r.im.tree,
            r.id("building"),
            Vec3::new(p[0] * 1_000, p[1] * 1_000, p[2] * 1_000),
        )
        .expect("the building is placed");
        [w.x / 1_000, w.z / 1_000]
    };
    let (table, bed) = (in_building([500, 0, 3_500]), in_building([500, 0, -3_500]));
    let down = r.place(table, Some(("building", Some(0))));
    let up = r.place(bed, Some(("building", Some(1))));
    let (low, high) = ("building/floor-0", "building/floor-1");
    for (name, from, place, want) in [
        ("crate_2", (low, [-900, 0, 3_500]), down, low),
        ("crate_3", (high, [-900, STOREY, -3_500]), up, high),
    ] {
        let (on, at) = r.put_named(0, name, from, "in", place).expect("put");
        println!("#11675 | {name} rests on {want} at {at:?} mm");
        assert_eq!(on, r.id(want), "{name}");
    }
    let open = [BOWLS_AT[0] + 13_000, BOWLS_AT[1]];
    let mut wrong = Vec::new();
    for (what, from, point, thing, want) in [
        (
            "in the open",
            ("ground", [0, 0, 9_000]),
            open,
            "crate_4",
            "ground",
        ),
        (
            "under the upper floor, from outside",
            ("ground", [0, 0, 9_000]),
            table,
            "crate_2",
            low,
        ),
        (
            "under the upper floor, from the room",
            (low, [-900, 0, 3_500]),
            table,
            "crate_2",
            low,
        ),
        (
            "on the upper floor, from that floor",
            (high, [-900, STOREY, -3_500]),
            bed,
            "crate_3",
            high,
        ),
    ] {
        let (on, off, end, why) = r.walk_to_point(from, point);
        println!(
            "#11675 | a point {what} | on {}, {off} mm from it | refused: {why:?} | end {end:?} |",
            r.named(on)
        );
        // Clear of the crate's side (0.25 m) by the body's room, and no farther than its corner asks.
        if why.is_some()
            || on != r.id(want)
            || !(530..=900).contains(&off)
            || !says_beside(&end, r.id(thing), off)
        {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// The fields of the last `souls:move-ended` of `body` in the log.
fn walk_end(dir: &Path, body: Id) -> BTreeMap<u64, Value> {
    let ended = parts(dir).into_iter().flat_map(|p| p.effects);
    let ended = ended.filter_map(|e| e.events).flatten();
    ended
        .filter(|v| v.name.as_str() == answers::MOVE_ENDED)
        .rfind(|v| v.fields.get(&1) == Some(&body.to_value()))
        .map(|v| v.fields)
        .expect("a walk of its ended")
}

/// Whether a walk's end says that it went beside `thing`, `off` mm from the point it was sent to (#11675).
fn says_beside(end: &BTreeMap<u64, Value>, thing: Id, off: i64) -> bool {
    end.get(&2) == Some(&Value::Bytes(answers::GOAL_MOVED.into()))
        && end.get(&9) == Some(&thing.to_value())
        && end.get(&10) == Some(&Value::Bytes(b"thing".to_vec()))
        && matches!(end.get(&7), Some(Value::Uint(mm)) if (*mm as i64 - off).abs() <= 2)
}

impl Run {
    /// The second Soul walks to `from` (a floor or the ground, mm in its frame), then is sent to `point` of the open
    /// ground's plan, mm: what it stands on then, how far from the point, mm, its walk's end, and why it was refused.
    fn walk_to_point(
        &mut self,
        from: (&str, [i64; 3]),
        point: [i64; 2],
    ) -> (Id, i64, BTreeMap<u64, Value>, Option<String>) {
        let (ground, on) = (self.id("ground"), self.id(from.0));
        let (soul, body) = &mut self.souls[1];
        let body = *body;
        soul.walk(on, from.1);
        let to = Value::Array(vec![int(point[0] * 1_000), int(0), int(point[1] * 1_000)]);
        let came = soul.act("eden:walk", Some(ground), BTreeMap::from([(1, to)]));
        let (on, at) = placed(&self.dir, body).expect("the body is in the log");
        let w = in_world(&self.im.tree, on, at).expect("placed");
        let (x, z) = (w.x / 1_000 - point[0], w.z / 1_000 - point[1]);
        let off = (x * x + z * z).isqrt();
        (on, off, walk_end(&self.dir, body), came.err())
    }

    /// The second Soul puts on the catalogue's body of the size class `class`.
    fn wear(&mut self, class: &str) {
        self.ask_wear(class)
            .unwrap_or_else(|e| panic!("wear {class}: {e}"));
    }

    /// As [`Run::wear`]: refused in the world's words.
    fn ask_wear(&mut self, class: &str) -> Result<(), String> {
        let words = Value::Bytes(class.as_bytes().to_vec());
        let words = BTreeMap::from([(worldd::words::WORDS, words)]);
        let ask = BTreeMap::from([(1, Value::Map(words))]);
        let mut worn = Err(String::new());
        for _ in 0..10 {
            let soul = &mut self.souls[1].0;
            worn = soul.act(skills::wear::VERB, None, ask.clone()).map(|_| ());
            // Its body moved between the asking and the change: ask again.
            if !(worn.as_ref()).is_err_and(|e| e.starts_with("body-change-stale")) {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        worn
    }

    /// The same, once it has walked to `at` of the open ground, mm: where a smaller body ended close to a wall or an edge
    /// a larger one may have no room.
    fn wear_in_the_open(&mut self, class: &str, at: [i64; 3]) {
        let ground = self.id("ground");
        self.souls[1].0.walk(ground, at);
        self.wear(class);
    }

    /// The facts' name of a node.
    fn named(&self, id: Id) -> String {
        let found = self.im.nodes.iter().find(|(_, n)| **n == id);
        found.map_or("another node", |(k, _)| k.as_str()).to_owned()
    }
}

/// Where the hut stands, mm: 4 m square inside, its floor 0.2 m up, open to its front (+z), its back wall a sill 0.9 m
/// high, a window over it and a lintel.
const HUT: [i64; 2] = [-16_000, 8_000];

/// #11675: the test world with the hut, a table 1.2 by 0.8 m in it under the window.
fn with_hut() -> String {
    let mut f = json::parse(&facts(false)).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let Some((_, Json::Arr(things))) = top.iter_mut().find(|(k, _)| k == "things") else {
        panic!("things")
    };
    let [x, z] = HUT;
    let ring = "[[-2000,-2000],[2000,-2000],[2000,2000],[-2000,2000]]";
    let hut = format!(
        r#"{{"id":"hut","def":"core-platform@1","ref":"core-platform@1","parent":null,"pose":[{x},0,{z},0],
            "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"hut",
            "solids":[[0,-2100,2200,100,0,0,1100,0,0],[0,-2100,2200,100,0,2300,2700,0,0],
                      [-2100,0,100,2000,0,0,2700,0,0],[2100,0,100,2000,0,0,2700,0,0]],
            "floors":[{{"level":0,"y":200,"polygon":{ring}}}],
            "rooms":[{{"id":"in","name":"In","floor":0,"pose":[0,200,0,0],"height":2400,"polygon":{ring}}}]}}"#
    );
    let table = format!(
        r#"{{"id":"table","def":"core-bowl@1","ref":"core-bowl@1","parent":"hut","pose":[0,200,-1590,0],
            "world":[{x},200,{z},0],"scale_ppm":1000000,"slot":{{"room":"in"}},"name":"table",
            "solids":[[0,0,600,400,0,0,750,0,0]]}}"#,
        z = z - 1_590
    );
    things.extend([hut, table].map(|t| json::parse(&t).unwrap()));
    f.to_json()
}

/// #11675, served: a point on a table under a window, 0.2 m in from the wall: the nearest place to stand lies outside,
/// under the sill, and the walk still ends in the room, from the room and from outside. A building's own wall parts
/// two sides at any height that stops a body.
#[test]
fn i11675_a_table_under_a_window_is_walked_to_in_its_room() {
    let mut r = Run::of("under-window", with_hut());
    let point = [HUT[0], HUT[1] - 1_800];
    let mut wrong = Vec::new();
    for (what, from) in [
        ("from the room", ("hut/floor-0", [0, 200, 1_000])),
        ("from outside", ("ground", [HUT[0], 0, HUT[1] + 5_000])),
    ] {
        let (on, off, end, why) = r.walk_to_point(from, point);
        println!(
            "#11675 | a table under a window, {what} | on {}, {off} mm from the point | refused: {why:?} | end {end:?} |",
            r.named(on)
        );
        // The room's nearest place is past the table's front, 0.9 m from the point; the one outside 0.7 m.
        if why.is_some()
            || on != r.id("hut/floor-0")
            || !(880..=1_150).contains(&off)
            || !says_beside(&end, r.id("table"), off)
        {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// The first cottage of the template Pond village, and the round table in its living room.
const COTTAGE: &str = "eden-house-1";
const COTTAGE_TABLE: &str = "living-table";

/// The template Pond village's facts, and the ids of its first cottage's lower floor and of the table in it.
fn village() -> (String, String, String) {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(format!("{root}/worlds/templates/pond-village/facts.json"));
    let text = text.expect("the template's facts");
    let f = json::parse(&text).unwrap();
    let things = f.get("things").and_then(Json::arr).unwrap();
    let of = |t: &Json, key: &str| {
        t.get(key)
            .and_then(Json::str)
            .unwrap_or_default()
            .to_owned()
    };
    let house = things.iter().find(|t| of(t, "name") == COTTAGE);
    let house = of(house.expect("the cottage"), "id");
    let inside = |t: &&Json| of(t, "name") == COTTAGE_TABLE && of(t, "parent") == house;
    let table = things.iter().find(inside);
    let table = of(table.expect("the cottage's table"), "id");
    (text, format!("{house}/floor-0"), table)
}

/// #11675, served: a body of the medium class walks from outside through a cottage's front door (1.2 m wide; it needs
/// 0.9 m) to a point beside the table, and out again.
///
/// - **Where it fits**, 1 m from the table: it ends there.
/// - **A little too close for it**, 0.41 m from the table's leg, where a standard body fits: it ends beside the table in
///   the same room and says so. Before, the only floor found at that point for its size was the flat roof, and the walk
///   was refused `spot-none-free`.
#[test]
fn i11675_a_medium_body_walks_through_a_cottage_door_to_a_point_beside_a_table() {
    let (text, room, table) = village();
    let mut r = Run::sized("cottage", text, "35,24", Some("medium"));
    r.wear("medium");
    let outside = ("ground", [35_175, 0, 22_000]);
    let mut wrong = Vec::new();
    for (what, point, moved) in [
        ("where it fits", [35_175, 16_500], false),
        ("too close to its leg", [35_175, 15_000], true),
    ] {
        let (on, off, end, why) = r.walk_to_point(outside, point);
        println!(
            "#11675 | a medium body, a point beside the table, {what} | on {}, {off} mm from it | refused: {why:?} | end {end:?} |",
            r.named(on)
        );
        let said = says_beside(&end, r.id(&table), off);
        if why.is_some() || on != r.id(&room) || off > 200 || said != moved {
            wrong.push(what);
        }
    }
    let (on, off, _, why) = r.walk_to_point((&room, [1_175, 100, 1_500]), [35_175, 22_000]);
    println!(
        "#11675 | a medium body, out again | on {}, {off} mm from it | refused: {why:?} |",
        r.named(on)
    );
    if why.is_some() || on != r.id("ground") || off > 200 {
        wrong.push("out again");
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// Whether a walk's end says how far from the point it was sent to it ended, `off` mm, and names no thing (#11757).
fn says_off(end: &BTreeMap<u64, Value>, off: i64) -> bool {
    end.get(&2) == Some(&Value::Bytes(answers::GOAL_MOVED.into()))
        && !end.contains_key(&9)
        && !end.contains_key(&10)
        && matches!(end.get(&7), Some(Value::Uint(mm)) if (*mm as i64 - off).abs() <= 2)
}

/// Where the ledge stands, mm: a deck 2.4 m up over open ground, with a wall 1.1 m high along its west edge.
const LEDGE: [i64; 2] = [-26_000, -8_000];

/// #11757: the test world with the ledge, and the loft and the ledge with steps a medium body can come down.
fn with_ledge() -> String {
    let mut f = json::parse(&facts(false)).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let Some((_, Json::Arr(things))) = top.iter_mut().find(|(k, _)| k == "things") else {
        panic!("things")
    };
    // Both decks with steps 1 m deep: a medium body has no way down steps of 0.7 m.
    things.retain(|t| t.get("id") != Some(&Json::Str("loft".to_owned())));
    things.push(deck_with("loft", LOFT, LOFT_Y, 1_000));
    let wall = format!(
        r#""solids":[[-2950,0,50,4000,0,{LOFT_Y},{},0,0]]"#,
        LOFT_Y + 1_100
    );
    let ledge = deck_with("ledge", LEDGE, LOFT_Y, 1_000).to_json();
    let ledge = ledge.replacen(r#""solids":[]"#, &wall, 1);
    assert!(ledge.contains(&wall), "the ledge has its wall");
    things.push(json::parse(&ledge).unwrap());
    f.to_json()
}

/// #11757, served, for a standard and a medium body: a point a little too close to a wall or a floor's edge is walked to
/// on the storey nearest the walker's own height, and the end says how far from the point it is.
///
/// - **A room under an upper floor**, 0.1 m from a wall that floor does not have: from outside, the room's nearest place
///   (before, the floor above). The same point asked from the upper floor, and from the roof, where nothing stands: that
///   floor's, and the roof's, at the point.
/// - **A wall beside a drop**, and an open edge, of a deck over open ground: the deck (before, the ground under it).
/// - **The outside of the building's wall**: the ground, never the room behind it.
/// - **The ground under a deck's edge** (#11386): the ground, at the point, for whoever is not on that deck: from the
///   ground, and from a roof and an upper floor of a building (before, the deck's edge).
///
/// What starts on that roof and that upper floor is the standard body's alone: a medium one has no way down from there,
/// and nobody is changed into it there (`i11969_…`).
#[test]
fn i11757_a_point_too_close_to_a_wall_is_walked_to_on_its_own_storey() {
    let mut r = Run::sized("wall", with_ledge(), "-30,14", Some("medium"));
    let in_building = |r: &Run, p: [i64; 3]| {
        let at = Vec3::new(p[0] * 1_000, p[1] * 1_000, p[2] * 1_000);
        let w = in_world(&r.im.tree, r.id("building"), at).expect("the building is placed");
        [w.x / 1_000, w.z / 1_000]
    };
    let wall = in_building(&r, [2_800, 0, 4_700]);
    let outer = in_building(&r, [0, 0, -BUILDING_WIDTH / 2 - 300]);
    let (low, high, roof) = ("building/floor-0", "building/floor-1", "building/floor-2");
    let (ledge, loft) = ("ledge/floor-0", "loft/floor-0");
    let [x, z] = in_building(&r, [0, 0, -9_000]);
    let outside = ("ground", [x, 0, z]);
    let mut wrong = Vec::new();
    for class in ["standard", "medium"] {
        // On the open ground, where the last walk of the class before ended.
        r.wear(class);
        for (what, from, point, want, moved) in [
            ("outside the building", outside, outer, "ground", true),
            ("in a room, from outside", outside, wall, low, true),
            (
                "the same, from the upper floor",
                (high, [5_000, STOREY, 4_700]),
                wall,
                high,
                false,
            ),
            (
                "the same, from the roof",
                (roof, [0, 2 * STOREY, 4_700]),
                wall,
                roof,
                false,
            ),
            (
                "by a wall beside a drop",
                (ledge, [0, LOFT_Y, 0]),
                [LEDGE[0] - 2_700, LEDGE[1]],
                ledge,
                true,
            ),
            (
                "by an open edge",
                (loft, [0, LOFT_Y, 0]),
                [LOFT[0] - 2_800, LOFT[1]],
                loft,
                true,
            ),
            (
                "under that edge, from the ground",
                outside,
                [LOFT[0] - 2_800, LOFT[1]],
                "ground",
                false,
            ),
            (
                "under that edge, from a roof",
                (roof, [0, 2 * STOREY, 4_700]),
                [LOFT[0] - 2_800, LOFT[1]],
                "ground",
                false,
            ),
            (
                "under that edge, from an upper floor",
                (high, [5_000, STOREY, 4_700]),
                [LOFT[0] - 2_800, LOFT[1]],
                "ground",
                false,
            ),
            (
                "the open ground, from the roof",
                (roof, [0, 2 * STOREY, 4_700]),
                [x, z],
                "ground",
                false,
            ),
            (
                "the open ground, from the upper floor",
                (high, [5_000, STOREY, 4_700]),
                [x, z],
                "ground",
                false,
            ),
        ] {
            // Upstairs and on the roof a medium body has no way down, and nobody is changed into it there (#11969).
            if class == "medium" && [high, roof].contains(&from.0) {
                continue;
            }
            let (on, off, end, why) = r.walk_to_point(from, point);
            println!(
                "#11757 | {class}, {what} | on {}, {off} mm from it | refused: {why:?} | end {end:?} |",
                r.named(on)
            );
            let most = if moved { 550 } else { 200 };
            if why.is_some() || on != r.id(want) || off > most || moved != says_off(&end, off) {
                wrong.push(format!("{class}, {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// #11969, served: upstairs and on the roof, where a medium body has no way down (the stairs and the ladder are too
/// narrow for it), a standard one is not changed into it: it is told so and what to do, stays as it is, and walks down.
/// On the open ground it changes. Before, it was changed up there and could not leave the floor any more.
#[test]
fn i11969_a_change_of_body_that_would_shut_its_wearer_in_is_refused() {
    let mut r = Run::sized("shut-in", with_ledge(), "-30,14", Some("medium"));
    let ground = r.id("ground");
    for (floor, at) in [
        ("building/floor-1", [5_000, STOREY, 4_700]),
        ("building/floor-2", [0, 2 * STOREY, 4_700]),
    ] {
        let up = r.id(floor);
        r.souls[1].0.walk(up, at);
        let told = r.ask_wear("medium").expect_err("it would be shut in");
        println!("#11969 | {floor} | {told}");
        assert!(
            told.starts_with("size-no-way-out") && told.contains("Walk out first"),
            "{floor}: {told}"
        );
        // Still the body that can: it walks down.
        r.souls[1].0.walk(ground, [-30_000, 0, 14_000]);
    }
    r.wear("medium");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// #11941, served: a Soul up on a deck follows one who stands on the ground under it and walks about there. The follower
/// goes down the steps and ends beside its leader on the ground (before, it stayed on the deck, over its leader's head).
#[test]
fn i11941_a_soul_on_a_deck_follows_one_on_the_ground_under_it_down_to_the_ground() {
    let mut r = Run::of("follow-down", facts(false));
    let (ground, loft) = (r.id("ground"), r.id("loft/floor-0"));
    let (leader, follower) = (r.souls[0].1, r.souls[1].1);
    // From the ground beside the deck to the ground under it: a point is taken on the walker's own storey.
    let [x, z] = LOFT;
    for at in [[x - 5_000, 0, z], [x - 1_000, 0, z - 1_000]] {
        r.souls[0].0.walk(ground, at);
    }
    r.souls[1].0.walk(loft, [0, LOFT_Y, 0]);
    r.souls[1]
        .0
        .send("souls:follow", Some(leader), BTreeMap::new());
    r.souls[0].0.walk(ground, [x + 1_000, 0, z - 2_000]);
    std::thread::sleep(Duration::from_secs(25));
    let (_, to) = placed(&r.dir, leader).expect("the leader is in the log");
    let (on, at) = placed(&r.dir, follower).expect("the follower is in the log");
    let off = [(at.x - to.x) / 1_000, (at.z - to.z) / 1_000];
    println!(
        "#11941 | follows on {} | {off:?} mm from its leader |",
        r.named(on)
    );
    assert_eq!(r.named(on), "ground");
    assert!((off[0].pow(2) + off[1].pow(2)).isqrt() < 2_500, "{off:?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}

/// #11757, served: a point 0.28 m from the back wall of a cottage's living room, its flat roof over it, is walked to in
/// the room by a standard and by a medium body, from outside and from the room. Before, the walk took the roof for its
/// goal and was refused `spot-none-free`.
#[test]
fn i11757_a_point_close_to_a_cottage_wall_is_walked_to_in_its_room() {
    let (text, room, _) = village();
    let mut r = Run::sized("cottage-wall", text, "35,24", Some("medium"));
    let point = [35_175, 12_500];
    let mut wrong = Vec::new();
    for class in ["standard", "medium"] {
        if class == "medium" {
            r.wear_in_the_open(class, [35_175, 0, 22_000]);
        }
        for (what, from) in [
            ("from outside", ("ground", [35_175, 0, 22_000])),
            ("from the room", (room.as_str(), [1_175, 100, 1_500])),
        ] {
            let (on, off, end, why) = r.walk_to_point(from, point);
            println!(
                "#11757 | {class}, a cottage wall, {what} | on {}, {off} mm from it | refused: {why:?} | end {end:?} |",
                r.named(on)
            );
            if why.is_some() || on != r.id(&room) || off > 400 || !says_off(&end, off) {
                wrong.push(format!("{class}, {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let _ = std::fs::remove_dir_all(r.dir.parent().unwrap());
}
