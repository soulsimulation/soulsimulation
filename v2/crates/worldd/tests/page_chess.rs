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


mod world_child;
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
        let rows = match replica::kinds::defined::slots_of(entry) { Some(Value::Array(a))=>a, _=>Vec::new() };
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

    let table=entry("games/chess_table.json");
    for (k,v) in top.iter_mut() {
        match (k.as_str(),v) {
            ("kinds",Json::Arr(a))=>a.extend(["chess_table","television","wall_board"].map(kind)),
            ("things",Json::Arr(a))=>{
                a.push(thing("chess_table",&table,(-6000,31000,0)));
                a.push(thing("television",&entry("music/television.json"),(4000,31000,0)));
                a.push(thing("wall_board",&entry("signage/wall_board.json"),(7500,31000,0)));
            }
            _=>{}
        }
    }
    f.to_json()
}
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

fn mv(from: u64, to: u64) -> BTreeMap<u64, Value> {
    let pair =
        |k: &str, v: u64| Value::Array(vec![Value::Bytes(k.as_bytes().to_vec()), Value::Uint(v)]);
    BTreeMap::from([(
        1,
        Value::Array(vec![
            pair("from", from),
            pair("to", to),
            pair("promotion", 0),
        ]),
    )])
}

fn words(arg: &str, text: &str) -> BTreeMap<u64, Value> {
    BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(arg.as_bytes().to_vec()),
            Value::Map(BTreeMap::from([(
                23,
                Value::Bytes(text.as_bytes().to_vec()),
            )])),
        ])]),
    )])
}


#[test]
fn play_three(){
    let text = world();
    let im = import_eden::load(&text).expect("the world loads");
    let lineage = im.nodes["world"].scope();
    let table = im.nodes["chess_table"];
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
    let mut souls: Vec<Client> = (1..=2)
        .map(|n| {
            let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
            let mut c = Client(s, Id::new(Scope([0xc1; 16]), n).unwrap(), 0, lineage);
            c.done(JOIN, None);
            c
        })
        .collect();

    souls[0].done("eden:switch_on", Some(im.nodes["television"]));
    souls[0].done_with("eden:show", Some(im.nodes["television"]), words("words","White to play"));
    souls[0].done_with("eden:write", Some(im.nodes["wall_board"]), words("words","Open chess"));
    println!("Television and board set");
    souls[0].done("eden:play_white",Some(table));
    souls[1].done("eden:play_black",Some(table));
    souls[0].done("eden:begin",Some(table));
    println!("Both seated. Board opened.");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut recorder = Command::new("node")
        .arg("tools/playtest/chess.browser.mjs")
        .current_dir(repo)
        .env("SCENES", &dir)
        .spawn().unwrap();

    for (i,(n,color,from,to)) in [(0,"white",12,28),(1,"black",51,35),(0,"white",28,35)].into_iter().enumerate() {
        if i>0 { std::thread::sleep(Duration::from_millis(2500)); }
        let next=dir.join("ready0");
        for _ in 0..180 {
            if next.exists() || recorder.try_wait().unwrap().is_some(){break;}
            std::thread::sleep(Duration::from_millis(700));
        }
        assert!(next.exists(),"missing cue {i}");
        souls[n].done_with(&format!("eden:move_{color}"),Some(table),mv(from,to));
        println!("{color} {from} to {to} accepted");
    }
    for (n,winner,action) in [(0,"black","eden:resign_white"),(1,"white","eden:resign_black")]{
        while !dir.join(format!("winner-{winner}")).exists() {
            assert!(recorder.try_wait().unwrap().is_none());
            std::thread::sleep(Duration::from_millis(300));
        }
        if n>0 { souls[0].done("eden:begin",Some(table)); }
        souls[n].done(action,Some(table));
        std::fs::write(dir.join(format!("won-{winner}")),"").unwrap();
    }
    assert!(recorder.wait().unwrap().success());
    drop(served);
}
