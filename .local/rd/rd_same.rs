//! The same worlds archived by two builds: each call of the store in its order, with its bytes, for a comparison.
use archive::{Archiver, Base, bundle_body, script};
use directoryd::directory::store::{Memory, Object, Store, When};
use replica::effects::{Body, Change, Header, Part, Refusal};
use replica::encode::{Name, Value, to_hex};
use replica::ids::{Hash, Id, Purpose, Scope, Version, sha256};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const PREFIX: &str = "worlds/same/";

/// A store that a start finds as it was left, and that says each call.
#[derive(Clone, Copy)]
struct Told<'a> {
    kept: &'a Memory,
    said: &'a RefCell<Vec<String>>,
}
impl Told<'_> {
    fn say(&self, s: String) {
        self.said.borrow_mut().push(s);
    }
}
impl Store for Told<'_> {
    fn get(&self, key: &str) -> Result<Option<Object>, Refusal> {
        let o = self.kept.get(key)?;
        self.say(format!("get {key} {}", o.is_some()));
        Ok(o)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> Result<String, Refusal> {
        let how = match when {
            When::Absent => "absent",
            When::Is(_) => "is",
        };
        self.say(format!("put {key} {how} {} {}", bytes.len(), to_hex(&sha256(bytes))));
        match (when, self.kept.get(key)?) {
            (When::Absent, Some(old)) => self.kept.put(key, bytes, When::Is(&old.etag)),
            _ => self.kept.put(key, bytes, when),
        }
    }
    fn list(&self, prefix: &str) -> Result<Vec<String>, Refusal> {
        let l = self.kept.list(prefix)?;
        self.say(format!("list {prefix} {}", l.len()));
        Ok(l)
    }
    fn delete(&self, key: &str) -> Result<(), Refusal> {
        self.say(format!("delete {key}"));
        self.kept.delete(key)
    }
}

/// `records` archived in three lives: one that is killed at two thirds, one to the end and stopped, and a still start.
fn lives<'a>(
    name: &str,
    t: Told<'a>,
    open: &dyn Fn(Told<'a>) -> Archiver<Told<'a>>,
    records: &[Vec<u8>],
    each: usize,
    small: bool,
) {
    let all = records.len();
    for (life, to, stop) in [("killed", all * 2 / 3, false), ("whole", all, true), ("still", all, true)] {
        t.say(format!("== {name} {life} to {to}"));
        let mut a = open(t);
        if small {
            a.packer.set_target(20_000);
        }
        let from = if a.is_based() { usize::try_from(a.source_cursor()).unwrap() } else { 0 };
        for (n, r) in records.iter().enumerate().take(to).skip(from) {
            a.push(n as u64, r.clone()).expect("archives");
            if (n + 1) % each == 0 {
                a.publish_open().expect("publishes");
            }
        }
        a.publish_open().expect("publishes");
        if stop {
            a.flush().expect("flushes");
        }
    }
    let keys = t.kept.list("").expect("lists");
    let minute = |k: &&String| k.contains("/bundles/") && !k.ends_with("/index");
    println!(
        "SAME {name}: {all} records, {} keys, {} minutes, {} lines",
        keys.len(),
        keys.iter().filter(minute).count(),
        t.said.borrow().len()
    );
    for k in keys {
        let o = t.kept.get(&k).expect("get").expect("there");
        let end = format!("end {k} {} {}", o.bytes.len(), to_hex(&sha256(&o.bytes)));
        t.said.borrow_mut().push(end);
    }
}

fn out(name: &str, said: &RefCell<Vec<String>>) {
    let to = PathBuf::from(std::env::var("RD_OUT").expect("RD_OUT"));
    std::fs::create_dir_all(&to).unwrap();
    std::fs::write(to.join(name), said.borrow().join("\n")).unwrap();
}

/// Seconds of world time: twenty minutes, then two of the next day.
fn seconds() -> impl Iterator<Item = u64> {
    (0..1_200u64).chain(86_400..86_520)
}

type Queue = Rc<RefCell<Vec<Vec<u8>>>>;

fn scripted(rooms: usize) -> (script::World, Queue) {
    let queue: Queue = Rc::default();
    let q = queue.clone();
    let log: script::world::Logger = Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()));
    (script::world(rooms, 10, Some(log)), queue)
}

#[test]
fn placed() {
    let (mut w, queue) = scripted(3);
    for t in seconds() {
        script::tick(&mut w, t * 20, 5, 7 * 20);
    }
    let records = queue.borrow_mut().split_off(0);
    let n = w.tree.node(w.tree.root()).unwrap();
    let (root, kind) = (n.id(), n.kind().clone());
    let (kept, said) = (Memory::default(), RefCell::default());
    let header = w.header.clone();
    let t = Told { kept: &kept, said: &said };
    let open = |t| Archiver::open(t, PREFIX, &header, root, kind.clone()).expect("opens");
    lives("placed", t, &open, &records, 7, true);
    out("placed", &said);

    // Its stored minutes, damaged in every way: what each is refused as, or what it holds.
    let mut faults = Vec::new();
    let mut x = 88172645463325252u64;
    let mut next = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let keys = kept.list("").unwrap();
    let minutes: Vec<_> = keys
        .iter()
        .filter(|k| k.contains("/bundles/") && !k.ends_with("/index"))
        .collect();
    let mut names = std::collections::BTreeMap::<String, u64>::new();
    for i in 0..6_000 {
        let mut bad = kept.get(minutes[next(minutes.len())]).unwrap().unwrap().bytes;
        let how = match i % 5 {
            0 => {
                let at = next(bad.len());
                bad[at] ^= 1 << next(8);
                format!("bit {at}")
            }
            1 => {
                let to = next(bad.len());
                bad.truncate(to);
                format!("cut {to}")
            }
            2 => {
                let at = next(bad.len());
                let to = (at + 1 + next(64)).min(bad.len());
                bad[at..to].fill(0);
                format!("zeros {at}..{to}")
            }
            3 => {
                for b in &mut bad {
                    *b = next(256) as u8;
                }
                "noise".into()
            }
            _ => {
                let more = next(40);
                bad.resize(bad.len() + more, 0xff);
                format!("longer {more}")
            }
        };
        let is = match bundle_body(&bad) {
            Ok(b) => format!("reads {}", to_hex(&sha256(&b))),
            Err(e) => e.name.to_owned(),
        };
        let word = is.split(' ').next().unwrap().to_owned();
        *names.entry(word).or_default() += 1;
        faults.push(format!("{i} {how}: {is}"));
    }
    println!("SAME faults: {names:?}");
    out("faults", &RefCell::new(faults));
}

#[test]
fn fork() {
    let (mut w, _) = scripted(3);
    let mut mapping = w.entry(w.header.zone, vec![]);
    mapping.body = Body::Time(vec![replica::time::TimeEffect::Mapping(
        replica::time::Mapping::new(0, 0, 1, 1).unwrap(),
    )]);
    w.commit(vec![mapping]);
    let version = Version {
        lineage: w.header.lineage,
        zone: w.header.zone,
        epoch: w.header.epoch,
        sequence: w.tree.next(),
    };
    let dir = std::env::temp_dir().join(format!("rd-same-{}", std::process::id()));
    let parent = dir.join("parent");
    let mut points = sim::checkpoint::Checkpoints::open(&parent, 1, Default::default()).unwrap();
    points.take(&mut w.tree, version, 0, b"parent-seed").unwrap();
    points.wait().unwrap();
    let forked = sim::checkpoint::fork::fork_with_kinds(
        &parent,
        &dir.join("child"),
        sim::checkpoint::fork::Request {
            through: w.souls[0],
            scope: Scope([0x59; 16]),
            seed: b"child-seed".to_vec(),
            real_us: 59_500_000,
            build: Hash::of(Purpose::Fixture, b"rd-same").to_bytes(),
            every: 1,
        },
        &w.header.kinds,
    )
    .expect("forks");
    let bytes = std::fs::read(dir.join("child/ckpt/ckpt-00000000000000000000")).unwrap();
    let base = Base::read(forked.header.stored(), &bytes).expect("a base");
    let mut records = vec![forked.head.clone()];
    // It goes on an hour after its parent's last moment: a room changes each second, in one of three fields.
    let (header, mut tree) = (forked.header.clone(), forked.tree);
    let rooms = w.rooms.clone();
    for (i, t) in seconds().enumerate() {
        let room: Id = rooms[i % rooms.len()];
        let set = Change::Set {
            node: room,
            field: 200 + (i % 3) as u64,
            to: Value::Uint(t),
            by: None,
        };
        let mut e = w.entry(room, vec![set]);
        e.envelope.sequence = tree.next();
        e.envelope.at = 3_600_000_000 + t as i64 * 1_000_000;
        let part = Value::Map(
            [
                (1, Value::Bytes(header.hash().to_bytes())),
                (2, Value::Array(vec![e.to_value()])),
            ]
            .into(),
        );
        let part = replica::encode::encode(&part).unwrap();
        tree.apply(&header, &Part::read(&part).unwrap()).expect("applies");
        records.push(part);
    }
    let (kept, said) = (Memory::default(), RefCell::default());
    let t = Told { kept: &kept, said: &said };
    let open = |t| Archiver::open_based(t, PREFIX, &base).expect("opens");
    lives("fork", t, &open, &records, 7, true);
    out("fork", &said);
}

/// The logs of served worlds: the folders in `RD_WORLDS`.
#[test]
fn served() {
    let Ok(under) = std::env::var("RD_WORLDS") else {
        return;
    };
    let mut dirs: Vec<_> = std::fs::read_dir(under).unwrap().flatten().map(|e| e.path()).collect();
    dirs.sort();
    for dir in dirs {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let header = Header::read(&std::fs::read(dir.join("header")).unwrap()).expect("a header");
        let file = sim::log::FileStore::open(&dir.join("log")).unwrap();
        let (_, rec) = sim::log::Log::open(file, 1).expect("a log");
        let first = std::fs::read(dir.join("checkpoints/ckpt-00000000000000000000")).ok();
        let base = first.and_then(|b| Base::read(header.stored(), &b).ok());
        let place = |k: &&Name| k.as_str().starts_with("souls:place@");
        let kind: Option<Name> = header.kinds.iter().find(place).cloned();
        let based = name.contains("fork");
        println!(
            "SAME {name}: from record {}, {} records, based {based}, a base {}",
            rec.first,
            rec.records.len(),
            base.is_some()
        );
        let input = |r: &Vec<u8>| sim::recorder::is_input(r);
        let records: Vec<Vec<u8>> = match based {
            true => rec.records,
            false => rec.records.into_iter().filter(|r| !input(r)).collect(),
        };
        let (kept, said) = (Memory::default(), RefCell::default());
        let t = Told { kept: &kept, said: &said };
        let each = (records.len() / 60).max(1);
        if based {
            let base = base.expect("a base");
            let open = |t| Archiver::open_based(t, PREFIX, &base).expect("opens");
            lives(&name, t, &open, &records, each, false);
        } else {
            let kind = kind.expect("a place");
            let open = |t| Archiver::open(t, PREFIX, &header, header.zone, kind.clone()).expect("opens");
            lives(&name, t, &open, &records, each, false);
        }
        out(&name, &said);
    }
}
