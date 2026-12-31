//! #11612: in the town by the sea, where it stands there, somebody sits down on a swing, another stands behind it and
//! pushes, on either side, and the first gets off. It stood in the water, where nobody can stand to take a place; and with
//! its back to the sea a push was done, but from the front, in the swing's way.
//!
//! Needs the town's facts file and a built `worldd`, from the repository root:
//! `node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-bombay-beach.json --map
//! content/worlds/mars/map.json --out .local/import-eden/mars-bombay-beach.facts.json`, then from `v2/`
//! `cargo test -p worldd --test shore_swing -- --ignored --nocapture` (`TOWN_FACTS` names another file).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use import_eden::json::{self, Json};
use replica::effects::Actor;
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use worldd::answers::{self, JOIN};

use testkit::world_child;
use world_child::SpawnWorld;

/// The world's end of the gateway's socket, as one Soul.
struct Client {
    socket: UnixStream,
    soul: Id,
    sent: u64,
    world: Scope,
}

impl Client {
    /// `verb` on `target`: nothing once it is done, or the name it was refused by.
    fn act(&mut self, verb: &str, target: Option<Id>) -> Result<(), String> {
        self.sent += 1;
        let i = Intent {
            actor: Actor::Soul(self.soul),
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters: BTreeMap::new(),
            sequence: self.sent,
            basis: Version {
                lineage: self.world,
                zone: Id::new(self.world, 0).unwrap(),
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
        let len = u32::try_from(bytes.len()).unwrap().to_be_bytes();
        self.socket.write_all(&len).unwrap();
        self.socket.write_all(&bytes).unwrap();
        loop {
            let mut len = [0u8; 4];
            self.socket.read_exact(&mut len).expect("an answer");
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            self.socket.read_exact(&mut frame).unwrap();
            let Value::Map(mut m) = decode(&frame).unwrap().value else {
                panic!("a frame")
            };
            let Some(Value::Map(a)) = m.remove(&2) else {
                panic!("an answer")
            };
            // A progress answer (kind 3 with the µs left) comes before the act's own answer: read past.
            match (a.get(&3), a.get(&answers::LEFT), a.get(&4)) {
                (Some(Value::Uint(3)), Some(Value::Uint(_)), _) => {}
                (Some(Value::Uint(1)), ..) => return Ok(()),
                (Some(Value::Uint(2)), _, Some(Value::Text(t))) => return Err(t.as_str().into()),
                other => panic!("an answer: {other:?}"),
            }
        }
    }
}

/// Where whoever is in no place stood last, by the world's log in `dir`: x and z on the open ground, m.
fn who_stands(dir: &Path) -> [f64; 2] {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut last = BTreeMap::new();
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        let Ok(Value::Map(m)) = decode(&r).map(|d| d.value) else {
            continue;
        };
        if let Some(Value::Array(rows)) = m.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                last.insert(body, pose);
            }
        }
    }
    let mut standing = last.values().filter(|p| p.frame.slot.is_none());
    let one = standing.next().expect("one stands");
    assert!(standing.next().is_none(), "{last:?}");
    [one.position.x, one.position.z].map(|v| v as f64 / 1e6)
}

struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "needs the town's facts file and a built worldd (see the module doc)"]
fn i11612_somebody_swings_by_the_sea_and_another_pushes() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = std::env::var("TOWN_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/mars-bombay-beach.facts.json"));
    let text = std::fs::read_to_string(&facts).expect("the town's facts file");
    let im = import_eden::load(&text).expect("the town loads");
    // The swing by its name in the template, and where it stands (mm).
    let all = json::parse(&text).unwrap();
    let swing = (all.get("things").expect("things").arr().iter())
        .find(|t| t.get("name").and_then(Json::str) == Some("swing-in-the-sea"))
        .expect("the town has its swing");
    let id = swing.get("id").and_then(Json::str).expect("its id");
    let at = swing.get("world").expect("its place").arr();
    let [x, z, turn] = [0, 2, 3].map(|k| at[k].int().expect("a whole number") as f64 / 1000.0);
    // A point of the swing's entry on the ground of the town, m.
    let entry = std::fs::read_to_string(format!("{root}/content/kinds/scenery/sea_swing.json"));
    let entry = json::parse(&entry.unwrap()).unwrap();
    let point = |name: &str| {
        let p = entry.get("points").and_then(|p| p.get(name)).unwrap();
        let p = p.get("at_mm").unwrap().arr();
        let [px, pz] = [0, 2].map(|k| p[k].int().unwrap() as f64 / 1000.0);
        let (sin, cos) = turn.to_radians().sin_cos();
        [x + px * cos + pz * sin, z - px * sin + pz * cos]
    };
    let swing = im.nodes[id];

    let dir = std::env::temp_dir().join(format!("shore-swing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let worldd = env!("CARGO_BIN_EXE_worldd");
    let seeded = Command::new(worldd)
        .args(["seed", "--facts", &facts, "--dir"])
        .arg(&dir)
        .args(["--entries", &format!("{root}/content/kinds")])
        .args(["--souls", "0", "--at", &format!("{x:.1},{:.1}", z - 8.0)])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&seeded.stderr);
    assert!(seeded.status.success(), "{said}");
    let mut child = Command::new(worldd)
        .args(["serve", "--dir"])
        .arg(&dir)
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
    let mut souls = [0xc1, 0xc2].map(|k| {
        let socket = UnixStream::connect(dir.join("gateway.sock")).unwrap();
        (socket.set_read_timeout(Some(Duration::from_secs(300)))).unwrap();
        let mut soul = Client {
            socket,
            soul: Id::new(Scope([k; 16]), 1).unwrap(),
            sent: 0,
            world: im.nodes["world"].scope(),
        };
        soul.act(JOIN, None).expect("born by the entry");
        soul
    });
    let mut wrong = Vec::new();
    for (who, verb, from) in [
        (0, "eden:swing", None),
        (1, "eden:push_left", Some("behind_2")),
        (1, "eden:push_right", Some("behind_1")),
        (0, "eden:get_off", None),
    ] {
        let answer = souls[who].act(verb, Some(swing));
        // Who pushes stands behind the swing, not in its way.
        let off = from.map(|from| {
            let ([a, b], [c, d]) = (who_stands(&dir), point(from));
            (a - c).hypot(b - d)
        });
        println!(
            "#11612 at ({x:.2}, {z:.2}): Soul {who}: {verb}: {answer:?}, off its place {off:.2?} m"
        );
        if answer.is_err() || off.is_some_and(|m| m > 0.3) {
            wrong.push((verb, answer, off));
        }
    }
    drop(served);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "{wrong:?}");
}
