// Socket, seed and replay helpers adapted from edit_served.rs. Kept here so this standalone
// target does not register tests in another lane's edit_served target.
use replica::effects::Actor;
use replica::encode::{Name, Value, encode};
use replica::ids::{Id, Scope};
use replica::intents::{Intent, Target};
use replica::pose::Vec3;
use replica::rules::json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use worldd::answers;
use testkit::world_child;
use world_child::SpawnWorld;
use testkit::served::{Got, Seeded, Served, connect_socket, created_by, crew_mark, logged, pinned_activity, seed_entries, seeded_entries, socket_end, thing_slots};
use testkit::values::{basis, int};

const M: i64 = 1_000_000;

fn serve_with(w: &Seeded, socket: &Path, bucket: Option<&Path>) -> Served {
    serve_env(w, socket, bucket, &[])
}

fn serve_env(w: &Seeded, socket: &Path, bucket: Option<&Path>, envs: &[(&str, &str)]) -> Served {
    serve_options(w, socket, bucket, envs, &[])
}

fn serve_options(
    w: &Seeded,
    socket: &Path,
    bucket: Option<&Path>,
    envs: &[(&str, &str)],
    options: &[&str],
) -> Served {
    let mut command = Command::new(env!("CARGO_BIN_EXE_worldd"));
    command.envs(envs.iter().copied());
    command
        .env("BRAIN_MODE", "fake")
        .env("WORLDD_TEST_MAP", "1")
        .env("DATA_DIR", &w.dir)
        .env("TMPDIR", w.dir.parent().unwrap());
    command
        .args(["serve", "--dir"])
        .arg(&w.dir)
        .arg("--socket")
        .arg(socket)
        .args(options);
    if let Some(bucket) = bucket {
        command
            .arg("--store")
            .arg(format!("folder:{}", bucket.display()));
    }
    let mut child = command
        .args(["--machine", "test-machine"])
        .env_remove("WORLDD_STORE")
        .env_remove("DIRECTORY_STORE_URL")
        .env_remove("SOULS_BACKUP_URL")
        .env_remove("SOULS_BACKUP_KEY_FILE")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn_world()
        .expect("worldd serve starts");
    let (tx, lines) = channel();
    let out = child.stdout.take().expect("stdout");
    let err = child.stderr.take().expect("stderr");
    for pipe in [Box::new(out) as Box<dyn Read + Send>, Box::new(err)] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for l in BufReader::new(pipe).lines().map_while(Result::ok) {
                // `SERVED_ECHO=1` shows everything the served world prints (with `--nocapture`), to read a failure.
                if l.starts_with("worldd: k18d-edit-stage ")
                    || std::env::var_os("SERVED_ECHO").is_some()
                {
                    eprintln!("{l}");
                }
                let _ = tx.send(l);
            }
        });
    }
    Served { child, lines }
}

fn served_copy(w: &Seeded) -> (replica::apply::Replica, replica::tree::Rules) {
    let mut rules = replica::tree::Rules::default();
    let text = std::fs::read_to_string(w.dir.join("world.kinds")).unwrap();
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        rules
            .kinds
            .extend(replica::world_model::parse_kinds(line).unwrap());
    }
    // Mirror the strict creator catalog projection: boot annotations preserve the raw pinned definitions,
    // while reconstructing the body's admission and the exact runtime activity keys used by serve::build.
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("# souls-boot-body"))
    {
        let target = line
            .strip_prefix("# souls-boot-body ")
            .filter(|s| !s.is_empty() && s.split_whitespace().count() == 1 && *s == s.trim())
            .expect("well-formed boot-body admission");
        rules
            .kinds
            .get_mut(target)
            .filter(|kind| kind.owner == "place")
            .expect("boot-body target is an existing full place kind")
            .children
            .insert("body".into());
    }
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("# souls-boot-activity"))
    {
        let fields: Vec<_> = line
            .strip_prefix("# souls-boot-activity ")
            .expect("well-formed boot-activity projection")
            .split_whitespace()
            .collect();
        let [target, activity] = fields.as_slice() else {
            panic!("well-formed boot-activity projection");
        };
        let (base, hash) = activity
            .split_once('@')
            .expect("a full runtime activity pin");
        assert!(
            !base.is_empty()
                && Name::new(base).is_some()
                && hash.len() == 68
                && hash.starts_with("1220")
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "a canonical full runtime activity pin"
        );
        assert!(
            rules
                .kinds
                .get(*target)
                .is_some_and(|kind| kind.owner == "place"),
            "boot-activity target is an existing full place kind"
        );
        // Its slots as the running world gives them: its entry's thing slots (0.135 C4), from the entries the world
        // was seeded with, when the test gave it some.
        let runtime = replica::world_model::Kind {
            owner: "activity".into(),
            children: Default::default(),
            slots: thing_slots(&seeded_entries(w), activity),
            hands: None,
            fields: Default::default(),
        };
        assert!(
            rules
                .kinds
                .get(*activity)
                .is_none_or(|kind| kind == &runtime),
            "boot-activity does not collide with another kind"
        );
        rules.kinds.insert((*activity).to_owned(), runtime);
        rules
            .kinds
            .get_mut(*target)
            .expect("validated place")
            .children
            .insert(base.to_owned());
    }
    let prefix = import_eden::header(w.root, &rules).unwrap();
    let records = sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records;
    let first = records
        .iter()
        .find(|record| !sim::recorder::is_input(record))
        .expect("the served log has a part");
    let first = replica::effects::Part::read(first).expect("a non-input log record is a part");
    let path = PathBuf::from(replica::stream::header_path(&prefix))
        .with_file_name(replica::encode::to_hex(&first.header));
    // The world writes it on another thread: right after a start its log can be there first.
    let file = w.dir.join("views").join(&path);
    let end = Instant::now() + Duration::from_secs(10);
    while !file.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let header = replica::effects::Header::read(
        &std::fs::read(&file).expect("the actual served header"),
    )
    .expect("a canonical served header");
    assert_eq!(
        header.hash().to_bytes(),
        first.header,
        "the header named by the part"
    );
    assert_eq!(
        replica::stream::header_path(&header),
        path.to_str().unwrap()
    );
    let mut copy = replica::apply::Replica::start(header.stored()).unwrap();
    for record in records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        let part = replica::effects::Part::read(&record).expect("a non-input log record is a part");
        if !part.effects.is_empty() {
            copy.apply(&part).unwrap();
        }
    }
    (copy, rules)
}

struct Hand {
    s: UnixStream,
    soul: Id,
    lineage: Scope,
    sequence: u64,
    /// The crew this Soul last acted in ([`crew_mark`]).
    crew: Option<Id>,
    /// The last intent as it was sent.
    last: Vec<u8>,
}

impl Hand {
    fn new(socket: &Path, w: &Seeded, soul: Id) -> Hand {
        let s = connect_socket(socket);
        s.set_read_timeout(Some(Duration::from_secs(90))).unwrap();
        Hand {
            s,
            soul,
            lineage: w.root.scope(),
            sequence: 0,
            crew: None,
            last: Vec::new(),
        }
    }

    fn send(&mut self, verb: &str, target: Id, parameters: BTreeMap<u64, Value>) {
        self.send_to(verb, Some(target), parameters);
    }

    fn send_to(&mut self, verb: &str, target: Option<Id>, mut parameters: BTreeMap<u64, Value>) {
        crew_mark(&mut self.crew, verb, target, &mut parameters);
        self.sequence += 1;
        let i = Intent {
            actor: Actor::Soul(self.soul),
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters,
            sequence: self.sequence,
            basis: basis(self.lineage, 0),
            expiry: answers::now() + 120_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&i.to_value()).unwrap();
        self.send_bytes(bytes);
    }

    fn send_bytes(&mut self, bytes: Vec<u8>) {
        self.s
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        self.s.write_all(&bytes).unwrap();
        self.last = bytes;
    }

    fn act(&mut self, verb: &str, target: Id, parameters: BTreeMap<u64, Value>) -> Got {
        self.send(verb, target, parameters);
        socket_end(&mut self.s)
    }

    fn walk_to(&mut self, ground: Id, at: Vec3) {
        let p = BTreeMap::from([(1, Value::Array(vec![int(at.x), int(0), int(at.z)]))]);
        self.send("eden:walk", ground, p);
    }
}

fn where_is(w: &Seeded, id: Id) -> (Option<Id>, Option<u64>, Vec3) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let h = t.handle(id).expect("the node");
    let n = t.node(h).unwrap();
    // A part in a crew's slot has no place of its own on the ground (the crew's node has no slot points).
    let at = sim::ground::scene::xform_to(t, h, t.handle(w.ground).unwrap())
        .map_or(Vec3::ZERO, |x| x.pos);
    (n.parent(), n.slot(), at)
}

/// Where `id` is on the ground and its own x and z axes there, each 1 m long (µm).
fn axes_of(w: &Seeded, id: Id) -> (Vec3, Vec3, Vec3) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let x = sim::ground::scene::xform_to(
        t,
        t.handle(id).expect("the node"),
        t.handle(w.ground).unwrap(),
    )
    .expect("on the ground");
    let axis = |v: Vec3| x.rot.rotate(v).expect("a turn");
    (x.pos, axis(Vec3::new(M, 0, 0)), axis(Vec3::new(0, 0, M)))
}

fn body_of(w: &Seeded, soul: Id) -> Id {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    t.links_at(soul)
        .iter()
        .filter(|e| t.ty(e).as_str() == "souls:body-of")
        .find_map(|e| Some(t.link(e.link)?.1[0]))
        .expect("a body")
}
