//! #5582: the first Soul born in a world walks. On the empty template (E105) the first Soul born was refused every
//! walk `spot-none-free` and stood by the entry; Souls born after it walked. Here, on a served world fresh from its
//! facts, the first three Souls born each walk to three points on the open ground, in turn.
//!
//! The empty template's facts are in the repository: `cargo test -p worldd --test first_walk -- --nocapture` from
//! `v2/`. Eden, the Mars camp and the Mars campus need their generated facts files (`EDEN_FACTS`,
//! `MARS_CAMP_FACTS`, `MARS_FACTS`; see `tests/eden.rs`, `sim`'s `tests/loading_yard.rs` and `tests/mars.rs`) and run
//! with `-- --ignored`.
//!
//! The `drill_` cases are the restore drill's (#9580, `tools/ops/restore-after-release.test.mjs`), which runs them by name
//! on worlds it serves and tells them which by the environment.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use directoryd::accounts::principal_text;
use directoryd::directory::store::{Store, When};
use directoryd::worlds::create::NameRecord;
use replica::edit::wire::{VERB, parameters};
use replica::edit::{Op, Ref, Spot};
use replica::effects::{Actor, Body, Change, Part};
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::kinds::defined;
use replica::pose::{Pose, Quat, Support, Vec3};
use replica::world_model::Audience;
use worldd::answers::{self, JOIN};

use testkit::world_child;
use world_child::SpawnWorld;

/// The world's end of the gateway's socket, as one Soul or as the world's creator: who acts, the last sequence it used,
/// the world's lineage, and the version a creator's edits are planned against (the newest an answer named).
struct Client(UnixStream, Actor, u64, Scope, u64);

impl Client {
    fn act(
        &mut self,
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) -> Result<Vec<u64>, String> {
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
                sequence: self.4,
            }
            .to_value(),
            expiry: answers::now() + 120_000_000,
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
        // A progress answer (kind 3 with the µs left) comes before the act's own answer: read past.
        let a = loop {
            let mut len = [0u8; 4];
            self.0.read_exact(&mut len).expect("an answer");
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            self.0.read_exact(&mut frame).unwrap();
            let Value::Map(mut m) = decode(&frame).unwrap().value else {
                panic!("a frame")
            };
            if let (Actor::Creator(_), Some(Value::Array(version))) = (self.1, m.get(&1))
                && let Some(Value::Uint(n)) = version.get(3)
            {
                self.4 = self.4.max(*n);
            }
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
        match (a.get(&3), a.get(&5), a.get(&4)) {
            (Some(Value::Uint(1)), Some(Value::Array(e)), _) => Ok(e
                .iter()
                .map(|v| if let Value::Uint(n) = v { *n } else { 0 })
                .collect()),
            (Some(Value::Uint(2)), _, Some(Value::Text(t))) => {
                // The refusal's words (field 8), what blocks and what to do next.
                let why = match a.get(&8) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    _ => "no words".to_owned(),
                };
                Err(format!("{}: {why}", t.as_str()))
            }
            other => panic!("an answer: {other:?}"),
        }
    }

    /// A walk to the point `(x, z)` m on `ground`.
    fn walk(&mut self, ground: Id, (x, z): (f64, f64)) -> Result<Vec<u64>, String> {
        let um = |m: f64| {
            let v = (m * 1e6) as i64;
            u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
        };
        let to = Value::Array(vec![um(x), um(0.0), um(z)]);
        self.act("eden:walk", Some(ground), BTreeMap::from([(1, to)]))
    }
}

struct Served(Child, PathBuf);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

/// `worldd seed` from `facts` with the kind library as entries and births from `at` (`x,z` m), then `worldd serve`.
fn serve(facts: &str, at: &str, tag: &str) -> Served {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("first-walk-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let worldd = env!("CARGO_BIN_EXE_worldd");
    let seeded = Command::new(worldd)
        .args(["seed", "--facts", facts, "--dir"])
        .arg(&dir)
        .args(["--entries", &format!("{root}/content/kinds")])
        .args(["--souls", "0", "--at", at])
        .output()
        .unwrap();
    assert!(
        seeded.status.success(),
        "{}",
        String::from_utf8_lossy(&seeded.stderr)
    );
    let mut child = Command::new(worldd)
        .args(["serve", "--dir"])
        .arg(&dir)
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child, dir);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    // The world's stdout stays read: with the pipe closed, its next line would panic the thread that wrote it.
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

fn soul_id(n: u64) -> Id {
    Id::new(Scope([0xc1; 16]), n).unwrap()
}

/// Soul `n` joined on the world's socket in `dir`: born by the entry.
fn join(dir: &Path, n: u64, lineage: Scope) -> Client {
    let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
    let mut soul = Client(s, Actor::Soul(soul_id(n)), 0, lineage, 0);
    soul.act(JOIN, None, BTreeMap::new())
        .expect("born by the entry");
    soul
}

/// The first three Souls born in the world from `facts`, births from `at` (`x,z` m, the entry), each walk in turn to
/// three points `d` m from the entry: every walk ends done. Returns what failed.
fn three_born_walk(facts: &str, (ex, ez): (f64, f64), d: f64, tag: &str) -> Vec<String> {
    let im = import_eden::load(&std::fs::read_to_string(facts).expect("the facts file"))
        .expect("the world loads");
    let (ground, lineage) = (im.nodes["ground"], im.nodes["world"].scope());
    let served = serve(facts, &format!("{ex},{ez}"), tag);
    let points = [(ex + d, ez + d), (ex - d, ez + d / 2.0), (ex, ez - d)];
    let mut failed = Vec::new();
    for n in 1..=3 {
        let mut soul = join(&served.1, n, lineage);
        for &p in &points {
            let walked = soul.walk(ground, p);
            println!("{tag}: Soul {n} (born {n}th) to {p:?}: {walked:?}");
            if let Err(e) = walked {
                failed.push(format!("Soul {n} to {p:?}: {e}"));
            }
        }
    }
    failed
}

#[test]
fn the_first_soul_born_on_the_empty_template_walks() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = format!("{root}/worlds/templates/empty/facts.json");
    let failed = three_born_walk(&facts, (0.0, 0.0), 4.0, "empty");
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 9 of 9 walks end done since #5595's truer walks (#5609): at its point (78, 3), beside a bench, each Soul is given
/// the nearest clear ground, 0.1 m off. Before, 6 of 9: the walk was granted a place across the bench.
#[test]
#[ignore = "needs the generated Eden 2026 facts file (EDEN_FACTS; tests/eden.rs)"]
fn the_first_soul_born_in_eden_walks() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = std::env::var("EDEN_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/eden-2026.facts.json"));
    let failed = three_born_walk(&facts, (74.0, -1.0), 4.0, "eden");
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The Mars camp is the `mars-camp` template, the one New world makes a Mars camp from.
#[test]
#[ignore = "needs the Mars camp's facts file (MARS_CAMP_FACTS; sim's tests/loading_yard.rs)"]
fn the_first_soul_born_in_the_mars_camp_walks() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = std::env::var("MARS_CAMP_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/mars-camp.facts.json"));
    let failed = three_born_walk(&facts, (0.0, 0.0), 4.0, "mars-camp");
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
#[ignore = "needs the Mars campus's facts file (MARS_FACTS; tests/mars.rs)"]
fn the_first_soul_born_on_the_mars_campus_walks() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = std::env::var("MARS_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/mars-two.facts.json"));
    let failed = three_born_walk(&facts, (-6.0, -30.0), 4.0, "mars-campus");
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Where each body stands by the world's log in `dir`, in the order they first appear in its body rows (the world is
/// seeded with none, so the order Souls joined). Not `body_at`: that reads `logged`, which leaves out records with no
/// effects (#5620).
fn bodies_at(dir: &Path) -> Vec<Vec3> {
    let mut order: Vec<Id> = Vec::new();
    let mut at: BTreeMap<Id, Vec3> = BTreeMap::new();
    for r in sim::log::recover(&std::fs::read(dir.join("log")).unwrap())
        .unwrap()
        .records
    {
        if sim::recorder::is_input(&r) {
            continue;
        }
        let p = Part::read(&r).unwrap();
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if !order.contains(&b) {
                    order.push(b);
                }
                at.insert(b, pose.position);
            }
        }
    }
    order.iter().map(|b| at[b]).collect()
}

/// Where the `k`th body joined is at rest: two reads of the log a second apart that agree.
fn at_rest(dir: &Path, k: usize) -> Vec3 {
    for _ in 0..30 {
        let a = bodies_at(dir)[k];
        std::thread::sleep(Duration::from_secs(1));
        if bodies_at(dir)[k] == a {
            return a;
        }
    }
    panic!("never at rest");
}

/// #5594: a Soul born on the ground's far edge line walks off it. Births by an entry at (120, 0) m on the empty
/// template (its ground ends at x = 128 m, a line between 16 m squares) fill the rings round it, nearest first; the
/// first spot of its eighth ring is (128, 0) m. Souls join until one is born there; it walks 12 m along the edge, and
/// comes to rest by its goal, 900 mm or more from where it was born. Before, the world did not find the spot it stood
/// on, and the walk was refused.
#[test]
fn a_soul_born_on_the_grounds_far_edge_line_walks() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = format!("{root}/worlds/templates/empty/facts.json");
    let im = import_eden::load(&std::fs::read_to_string(&facts).expect("the facts file"))
        .expect("the world loads");
    let (ground, lineage) = (im.nodes["ground"], im.nodes["world"].scope());
    let served = serve(&facts, "120,0", "edge-line");
    let on_line = |p: &Vec3| (p.x - 128_000_000).abs() < 1_000 && p.z.abs() < 1_000;
    let mut souls = Vec::new();
    let mut found = None;
    for n in 1..=120 {
        souls.push(join(&served.1, n, lineage));
        if n % 6 == 0 {
            found = bodies_at(&served.1).iter().position(on_line);
            if found.is_some() {
                break;
            }
        }
    }
    let k = found.unwrap_or_else(|| panic!("no Soul born on the line in {} births", souls.len()));
    let born = at_rest(&served.1, k);
    println!("Soul {} of {} born at {born:?}", k + 1, souls.len());
    let goal = (127.0, 12.0);
    let walked = souls[k].walk(ground, goal);
    println!("to {goal:?}: {walked:?}");
    let rest = at_rest(&served.1, k);
    let to = Vec3::new(127_000_000, 0, 12_000_000);
    let (off, moved) = (
        ((rest.x - to.x).pow(2) + (rest.z - to.z).pow(2)).isqrt(),
        ((rest.x - born.x).pow(2) + (rest.z - born.z).pow(2)).isqrt(),
    );
    println!("at rest at {rest:?}: {off} µm from its goal, {moved} µm from its birth");
    assert!(walked.is_ok(), "the walk: {walked:?}");
    assert!(off <= 1_000_000 && moved >= 900_000, "at rest at {rest:?}");
}

/// The world the restore drill serves: its folder (`DRILL_WORLD`), its open ground, its zone, and a client on its socket
/// (`DRILL_SOCKET`) for `actor`. Its sequences start at the time, so a later client's are later than an earlier one's.
fn drilled(actor: Actor) -> (PathBuf, Id, Id, Client) {
    let dir = PathBuf::from(told("DRILL_WORLD"));
    let facts = std::fs::read_to_string(dir.join("facts.json")).expect("the world's facts");
    let ground = import_eden::load(&facts).expect("the facts load").nodes["ground"];
    // The world's own lineage, which a fork's nodes from its template do not have.
    let header = replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap())
        .expect("the world's header");
    let s = UnixStream::connect(told("DRILL_SOCKET")).expect("the world's socket");
    s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
    let first = u64::try_from(answers::now()).unwrap();
    (
        dir,
        ground,
        header.zone,
        Client(s, actor, first, header.lineage, 0),
    )
}

fn told(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name}: set by the restore drill"))
}

/// Where `soul`'s body last came to rest by the world's log in `dir`: the log is read until two reads a second apart
/// agree.
fn soul_at_rest(dir: &Path, soul: Id) -> Pose {
    let read = || {
        let records = sim::log::look(&dir.join("log")).unwrap().records;
        let parts: Vec<Part> = records
            .iter()
            .filter(|r| !sim::recorder::is_input(r))
            .map(|r| Part::read(r).unwrap())
            .collect();
        let body = parts
            .iter()
            .flat_map(|p| &p.effects)
            .filter_map(|e| match &e.body {
                Body::Changes(c) => Some(c),
                _ => None,
            })
            .flatten()
            .find_map(|c| match &c.change {
                Change::Link {
                    ty, ends: [b, s], ..
                } if ty.as_str() == "souls:body-of" && *s == soul => Some(*b),
                _ => None,
            })
            .or_else(|| born_before(dir, soul))
            .expect("a body born for the Soul");
        parts
            .iter()
            .rev()
            .filter_map(|p| match p.rest.get(&answers::BODIES) {
                Some(Value::Array(rows)) => Some(rows),
                _ => None,
            })
            .flat_map(|rows| rows.iter().filter_map(worldd::bodies::read_row))
            .find(|(b, _, _)| *b == body)
            .expect("where the body is")
            .1
    };
    for _ in 0..30 {
        let a = read();
        std::thread::sleep(Duration::from_secs(1));
        if read() == a {
            return a;
        }
    }
    panic!("never at rest");
}

/// `soul`'s body in the newest checkpoint of the world in `dir`: a restored log begins there, and a served world cuts its
/// own, so the record of a birth before it is gone.
fn born_before(dir: &Path, soul: Id) -> Option<Id> {
    let r = sim::checkpoint::restore(&dir.join("checkpoints")).unwrap()?;
    let state = r.tree.to_state();
    let of = |ty: &str| ty.split('@').next() == Some("souls:body-of");
    let link = state
        .links
        .values()
        .find(|l| of(l.ty.as_str()) && l.ends[1] == soul);
    link.map(|l| l.ends[0])
}

/// The restore drill's Soul joins and walks to each point of `DRILL_TO` (`x,z` m, a space between two). It prints where
/// its body is at rest after each, `at rest <x> <y> <z>` in µm, and every walk ends done within a metre of its point.
#[test]
#[ignore = "run by tools/ops/restore-after-release.test.mjs in a world it serves"]
fn drill_a_soul_walks() {
    let soul = soul_id(1);
    let (dir, ground, _, mut client) = drilled(Actor::Soul(soul));
    match client.act(JOIN, None, BTreeMap::new()) {
        // Its body lives here since an earlier walk: a join would only change its words, and this one has none.
        Err(e) if e.starts_with("intent.no-words") => {}
        joined => drop(joined.expect("joined")),
    }
    for to in told("DRILL_TO").split_whitespace() {
        let (x, z) = to.split_once(',').expect("x,z");
        let (x, z): (f64, f64) = (x.parse().unwrap(), z.parse().unwrap());
        let walked = client.walk(ground, (x, z));
        let at = soul_at_rest(&dir, soul);
        assert_eq!(at.frame.node, ground, "at {to} it stands on the ground");
        let p = at.position;
        println!("to {to}: {walked:?}");
        println!("at rest {} {} {}", p.x, p.y, p.z);
        assert!(walked.is_ok(), "to {to}: {walked:?}");
        let off = |a: i64, m: f64| (a as f64 / 1e6 - m).abs();
        assert!(off(p.x, x) < 1.0 && off(p.z, z) < 1.0, "to {to}: {p:?}");
    }
    println!("records {}", log_end(&dir));
}

/// One past the number of the last record in the log of the world's folder `dir`.
fn log_end(dir: &Path) -> u64 {
    let log = sim::log::look(&dir.join("log")).unwrap();
    log.first + log.records.len() as u64
}

/// The hash of the state the world in `dir` holds after every record before `end`: its newest checkpoint and the log
/// after that, applied under its own header, as a start reads them.
fn state_before(dir: &Path, end: u64) -> String {
    let header =
        replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    let r = sim::checkpoint::restore(&dir.join("checkpoints"))
        .unwrap()
        .expect("a checkpoint");
    let at = r.root.record;
    assert!(at <= end, "a checkpoint at {at}, past {end}");
    let mut copy = replica::apply::Replica::restored(header, r.tree, r.root.version.sequence);
    let log = sim::log::look(&dir.join("log")).unwrap();
    assert!(
        log.first <= at,
        "the log begins at {}, after its checkpoint at {at}",
        log.first
    );
    for bytes in &log.after(at)[..usize::try_from(end - at).unwrap()] {
        if !sim::recorder::is_input(bytes) {
            copy.apply(&Part::read(bytes).unwrap())
                .expect("the log applies");
        }
    }
    to_hex(&replica::hash::state_hash(copy.tree()).unwrap().to_bytes())
}

/// The restore drill's comparison of a world's folder as it was lost (`DRILL_LOST`) with the one restored from its store
/// (`DRILL_WORLD`): every record of the restored log is the lost log's record of that number, they reach at least to
/// record `DRILL_RECORDS` (the end of the last walk), the last tick's own state hash (it covers the bodies) is among them,
/// and each folder, read as a start reads it, holds the same state after the last of them.
#[test]
#[ignore = "run by tools/ops/restore-after-release.test.mjs on two folders of one world"]
fn drill_the_restored_state_is_the_lost_one() {
    let (lost, back) = (
        PathBuf::from(told("DRILL_LOST")),
        PathBuf::from(told("DRILL_WORLD")),
    );
    // From its cut, as a start reads it: the records before that are given back to the disk.
    let read = |d: &Path| sim::log::look(&d.join("log")).unwrap();
    let (a, b) = (read(&lost), read(&back));
    let end = b.first + b.records.len() as u64;
    let least: u64 = told("DRILL_RECORDS").parse().unwrap();
    assert!(
        end >= least,
        "restored to record {end}, the last walk ended at {least}"
    );
    let from = a.first.max(b.first);
    let (was, is) = (a.after(from), b.after(from));
    assert!(was.len() >= is.len(), "more records than the lost log had");
    let differs = (0..is.len()).find(|&k| was[k] != is[k]);
    assert_eq!(differs, None, "a record differs, counted from {from}");
    let tick = is
        .iter()
        .rev()
        .find_map(|r| match Part::read(r).ok()?.rest.get(&answers::STATE) {
            Some(Value::Bytes(h)) => Some(to_hex(h)),
            _ => None,
        })
        .expect("a tick with a state hash");
    let (was, is) = (state_before(&lost, end), state_before(&back, end));
    println!(
        "records {from} to {end} the same; the last tick's state {tick}; the state after them {is}"
    );
    assert_eq!(was, is, "the state after record {end}");
}

/// The restore drill's creator (`DRILL_CREATOR`, `<32 hex>:<n>`, the one the world was made for) defines a kind of its own
/// and places two things of it, 1 m apart at `DRILL_AT` (`x,z` m). The record of the world's name (`DRILL_NAME`) is put in
/// its store (`DRILL_STORE`, a folder that has the world's row) as New world puts it: a served world looks for its creator
/// each half minute.
#[test]
#[ignore = "run by tools/ops/restore-after-release.test.mjs in a world it serves"]
fn drill_the_creator_places_its_own_kind() {
    let text = told("DRILL_CREATOR");
    let (scope, n) = text.split_once(':').expect("<32 hex>:<n>");
    let scope = replica::encode::from_hex(scope)
        .unwrap()
        .try_into()
        .unwrap();
    let creator = Id::new(Scope(scope), n.parse().unwrap()).unwrap();
    assert_eq!(principal_text(creator), text);
    let (_, ground, zone, mut client) = drilled(Actor::Creator(creator));
    let lineage = client.3;

    let store = directoryd::directory::folder::Folder::new(PathBuf::from(told("DRILL_STORE")));
    let name = told("DRILL_NAME");
    let record = NameRecord {
        name: name.clone(),
        lineage: lineage.0,
        zone,
        creator,
        source: [0; 16],
    };
    store
        .put(
            &NameRecord::key(&name),
            &record.to_bytes().unwrap(),
            When::Absent,
        )
        .expect("the name record");

    let entry = r#"{"format":"souls-entry/1","kind":"garden:stool","owner":"thing","geometry":{"bounds_mm":[400,450,400]},"text":{"name":"stool"}}"#;
    let full = defined::read(entry.as_bytes(), &|_| false).unwrap().full;
    let place = |kind: &str, parent: Id, at: Vec3, support: Support, fields| Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(parent),
        at: Spot {
            slot: None,
            position: at,
            orientation: Quat::IDENTITY,
            support,
        },
        audience: Audience::Everyone,
        fields,
    };
    let entry = BTreeMap::from([(defined::ENTRY, Value::Bytes(entry.as_bytes().to_vec()))]);
    let (defines, _) = defined::kind();
    let mut ops = vec![place(defines, zone, Vec3::ZERO, Support::None, entry)];
    let at = told("DRILL_AT");
    let (x, z) = at.split_once(',').expect("x,z");
    let (x, z): (i64, i64) = (x.parse().unwrap(), z.parse().unwrap());
    for k in 0..2 {
        let surface = Support::Surface {
            surface: ground,
            height: 0,
        };
        let p = Vec3::new((x + k) * 1_000_000, 0, z * 1_000_000);
        ops.push(place(&full, ground, p, surface, BTreeMap::new()));
    }
    let mut tries = 120;
    for op in ops {
        let done = loop {
            match client.act(VERB, None, parameters(std::slice::from_ref(&op))) {
                // The world has not read its creator's record yet, or it has moved on since the edit's basis.
                Err(e)
                    if (e.starts_with("edit.not-the-creator") || e.starts_with("edit.stale"))
                        && tries > 0 =>
                {
                    tries -= 1;
                    std::thread::sleep(Duration::from_secs(1));
                }
                other => break other,
            }
        };
        println!("the creator's edit: {done:?}");
        done.expect("the creator's edit is done");
    }
}
