//! #11612: in the town by the sea, where it stands there, somebody sits down on a swing, another pushes it from behind on
//! either side, and the first gets off. It stood in the water, where nobody can stand to take a place.
//!
//! Needs the town's facts file and a built `worldd`, from the repository root:
//! `node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-bombay-beach.json --map
//! content/worlds/mars/map.json --out .local/import-eden/mars-bombay-beach.facts.json`, then from `v2/`
//! `cargo test -p worldd --test shore_swing -- --ignored --nocapture` (`TOWN_FACTS` names another file).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use import_eden::json::{self, Json};
use replica::effects::Actor;
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use worldd::answers::{self, JOIN};

mod world_child;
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
    let [x, z] = [0, 2].map(|k| at[k].int().expect("whole millimetres") as f64 / 1000.0);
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
    let answers = [
        (0, "eden:swing"),
        (1, "eden:push_left"),
        (1, "eden:push_right"),
        (0, "eden:get_off"),
    ]
    .map(|(who, verb)| {
        let answer = souls[who].act(verb, Some(swing));
        println!("#11612 at ({x:.2}, {z:.2}): Soul {who}: {verb}: {answer:?}");
        (who, verb, answer)
    });
    drop(served);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(answers.iter().all(|(.., a)| a.is_ok()), "{answers:?}");
}
