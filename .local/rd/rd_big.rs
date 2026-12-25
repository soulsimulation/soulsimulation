//! Two builds over worlds with a minute too large, for a comparison: what each stores around it, and what a start takes.
use super::*;
use archive::WINDOW;
use replica::history::DayIndex;
use replica::ids::{Hash, Purpose, Version, sha256};
use replica::pose::{HandOff, Owner};
use std::time::Instant;

const SECOND: i64 = 1_000_000;
const MOST: usize = 144 << 20;

fn most_mb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let l = s.lines().find(|l| l.starts_with("VmHWM")).unwrap();
    l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024
}

/// A store in which a start writes over what the one before it left, as a bucket lets it.
#[derive(Clone, Copy)]
struct Over<'a>(&'a Memory);
impl Store for Over<'_> {
    fn get(&self, key: &str) -> Result<Option<Object>, Refusal> {
        self.0.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> Result<String, Refusal> {
        match (when, self.0.get(key)?) {
            (When::Absent, Some(old)) => self.0.put(key, bytes, When::Is(&old.etag)),
            _ => self.0.put(key, bytes, when),
        }
    }
    fn list(&self, prefix: &str) -> Result<Vec<String>, Refusal> {
        self.0.list(prefix)
    }
    fn delete(&self, key: &str) -> Result<(), Refusal> {
        self.0.delete(key)
    }
}

/// How a world's archiver opens.
struct How {
    header: Header,
    root: Id,
    kind: Name,
    base: Option<Base>,
}
impl How {
    fn open<'a>(&self, store: &'a Memory) -> Archiver<Over<'a>> {
        let store = Over(store);
        match &self.base {
            Some(base) => Archiver::open_based(store, PREFIX, base),
            None => Archiver::open(store, PREFIX, &self.header, self.root, self.kind.clone()),
        }
        .expect("opens")
    }
}

/// `w` as it goes on in a fork of it: how its archiver opens, and its first record.
fn forked(name: &str, w: &mut script::World) -> (How, Vec<u8>) {
    let dir = std::env::temp_dir().join(format!("rd-big-{name}-{}", std::process::id()));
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
    let parent = dir.join("parent");
    let mut points = sim::checkpoint::Checkpoints::open(&parent, 1, Default::default()).unwrap();
    points.take(&mut w.tree, version, 0, b"parent-seed").unwrap();
    points.wait().unwrap();
    let made = sim::checkpoint::fork::fork_with_kinds(
        &parent,
        &dir.join("child"),
        sim::checkpoint::fork::Request {
            through: w.souls[0],
            scope: Scope([0x59; 16]),
            seed: b"child-seed".to_vec(),
            real_us: 59_500_000,
            build: Hash::of(Purpose::Fixture, b"rd-big").to_bytes(),
            every: 1,
        },
        &w.header.kinds,
    )
    .expect("forks");
    let bytes = std::fs::read(dir.join("child/ckpt/ckpt-00000000000000000000")).unwrap();
    let base = Base::read(made.header.stored(), &bytes).expect("a base");
    w.header = made.header;
    w.tree = made.tree;
    w.next = w.tree.next();
    let how = opening(w, Some(base));
    (how, made.head)
}
fn opening(w: &script::World, base: Option<Base>) -> How {
    let n = w.tree.node(w.tree.root()).unwrap();
    How {
        header: w.header.clone(),
        root: n.id(),
        kind: n.kind().clone(),
        base,
    }
}

/// A change of a node, and who is told of it.
type Told = (Id, Audience, Change);

/// One part of `changes` at `at`, each an entry of its own, taken by the world without its rules.
fn laid(w: &mut script::World, at: i64, changes: Vec<Told>) -> Vec<u8> {
    let entries = changes.into_iter().map(|(node, audience, change)| {
        let mut e = w.entry(node, vec![change]);
        (e.envelope.at, e.envelope.audience) = (at, audience);
        e.to_value()
    });
    let entries: Vec<Value> = entries.collect();
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes(w.header.hash().to_bytes())),
        (2, Value::Array(entries)),
    ]));
    let bytes = encode(&part).expect("bytes");
    let read = Part::read(&bytes).expect("a part");
    w.tree.apply(&w.header, &read).expect("applies");
    bytes
}
fn set(node: Id, field: u64, to: Value) -> Told {
    let by = None;
    (node, Audience::Everyone, Change::Set { node, field, to, by })
}

/// A world of its own, told from its beginning: `rooms` of ten bodies and `things` things, then `more` as one part.
fn own(blocks: bool, rooms: usize, things: usize, more: &dyn Fn(&mut script::World) -> Vec<Told>) -> (script::World, How, Vec<Vec<u8>>) {
    let mut w = script::World::new();
    if blocks {
        // A world made now, which keeps tiles in blocks.
        w.header = w.header.beginning(1).expect("a header");
    }
    let told = std::rc::Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let to = told.clone();
    w.log = Some(Box::new(move |b: &[u8]| to.borrow_mut().push(b.to_vec())));
    for _ in 0..rooms {
        w.room(10, things);
    }
    w.log = None;
    let mut parts: Vec<Vec<u8>> = told.borrow().clone();
    let more = more(&mut w);
    parts.push(laid(&mut w, 0, more));
    let how = opening(&w, None);
    (w, how, parts)
}

/// Eight minutes in which four cups move, stop and are changed; in the third and the sixth more is changed than a
/// minute may hold, and what it left is small again after the third, and stays large after the sixth.
fn moving(fork: bool) -> (How, Vec<Vec<u8>>, Vec<usize>) {
    let made = |w: &mut script::World| -> Vec<Told> {
        let (room, kind) = (w.rooms[0], w.kinds["souls:cup"].clone());
        let cup = |i: i64| Change::Create {
            node: Id::new(Scope([0x33; 16]), i as u64 + 1).expect("an id"),
            kind: kind.clone(),
            pose: script::world::pose(room, None, i * 700),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(1, Value::Uint(1))]),
        };
        (0..4).map(|i| (room, Audience::Everyone, cup(i))).collect()
    };
    let cups: Vec<Id> = (1..5).map(|i| Id::new(Scope([0x33; 16]), i).expect("an id")).collect();
    // An own world tells its whole beginning; a fork begins with its parent's checkpoint.
    let (mut w, how, mut parts) = own(false, 3, 10, &made);
    let (how, t0) = if fork {
        let (how, head) = forked("moving", &mut w);
        parts = vec![head];
        (how, 3_600 * SECOND)
    } else {
        (how, 0)
    };
    let room = w.rooms[0];
    let mut cuts = Vec::new();
    for t in 0..480i64 {
        let (minute, second) = (t / 60, t % 60);
        for tick in 0..3i64 {
            let at = t0 + t * SECOND + tick * 300_000;
            let steps = cups.iter().enumerate().map(|(i, c)| {
                let stops = (second + i as i64) % 20 == 19 && tick == 2;
                let step = Change::Motion(HandOff {
                    node: *c,
                    at,
                    from: Owner::Mover,
                    to: Owner::Mover,
                    pose: script::world::pose(room, None, i as i64 * 700 + t * 10 + tick),
                    linear: Vec3::new(if stops { 0 } else { 20_000 }, 0, 0),
                    angular: Vec3::ZERO,
                });
                (*c, Audience::Everyone, step)
            });
            let steps = steps.collect();
            parts.push(laid(&mut w, at, steps));
        }
        let at = t0 + t * SECOND + 700_000;
        if second % 7 == 3 {
            let c = cups[(second % 4) as usize];
            parts.push(laid(&mut w, at, vec![set(c, 200, Value::Uint(t as u64))]));
        }
        if (minute == 2 || minute == 5) && (48..53).contains(&second) {
            let much = Value::Bytes(vec![second as u8; 30 << 20]);
            parts.push(laid(&mut w, at, vec![set(room, 200, much)]));
        }
        if minute == 2 && second == 57 {
            parts.push(laid(&mut w, at, vec![set(room, 200, Value::Uint(2))]));
        }
        let cut = [(2, 5), (2, 48), (2, 55), (3, 0), (3, 30), (5, 55), (7, 59)];
        if cut.contains(&(minute, second)) {
            cuts.push(parts.len());
        }
    }
    (how, parts, cuts)
}

/// The day's index: each minute it names, and what lies there; and what lies there that it does not name.
fn listed(store: &Memory) -> Vec<String> {
    let keys = store.list(&format!("{PREFIX}bundles/")).expect("lists");
    let mut out = Vec::new();
    let mut named = BTreeSet::new();
    for ix in keys.iter().filter(|k| k.ends_with("/index")) {
        let ix = DayIndex::read(&store.get(ix).unwrap().unwrap().bytes).expect("reads");
        for (start, key, hash) in ix.bundles {
            let is = match store.get(&key).unwrap() {
                None => "MISSING".to_owned(),
                Some(o) => match bundle_body(&o.bytes) {
                    Ok(b) => format!("{} {}", b.len(), &to_hex(&sha256(&b))[..16]),
                    Err(e) => e.name.to_owned(),
                },
            };
            named.insert(key);
            out.push(format!("  minute {} {} {is}", start / WINDOW, &to_hex(&hash)[..16]));
        }
    }
    let other = keys.iter().filter(|k| !k.ends_with("/index") && !named.contains(*k));
    out.push(format!("  not named {}", other.count()));
    out
}

/// What the minutes around are, whole and with starts at bad moments.
#[test]
fn around() {
    for fork in [true, false] {
        let name = if fork { "around-fork" } else { "around-placed" };
        let (how, parts, cuts) = moving(fork);
        println!("RD {name}: {} parts, cuts {cuts:?}", parts.len());
        let mut out = Vec::new();
        let mut say = |what: String, a: &mut Archiver<Over>, store: &Memory, t: Instant, mut left: Vec<i64>| {
            left.extend(a.left_out());
            let left: Vec<i64> = left.iter().map(|s| s / WINDOW).collect();
            println!("RD {name} {what}: left out {left:?}, {} s", t.elapsed().as_secs());
            out.push(format!("== {what}"));
            out.extend(listed(store));
        };
        let store = Memory::default();
        let (t, mut left) = (Instant::now(), Vec::new());
        let mut a = how.open(&store);
        for (n, p) in parts.iter().enumerate() {
            a.push(n as u64, p.clone()).expect("archives");
            if n % 25 == 24 {
                a.publish_open().expect("publishes");
                left.extend(a.left_out());
            }
        }
        a.flush().expect("flushes");
        say("in one run".into(), &mut a, &store, t, left);
        let after = a;
        drop(after);
        // One store, started again and again, killed at each cut but the last.
        let store = Memory::default();
        for (i, cut) in cuts.iter().chain(cuts.last()).enumerate() {
            let t = Instant::now();
            let mut a = how.open(&store);
            for (n, p) in parts[..*cut].iter().enumerate() {
                a.push(n as u64, p.clone()).expect("archives");
            }
            a.publish_open().expect("publishes");
            say(format!("start {i} to {cut}"), &mut a, &store, t, vec![]);
            if *cut == parts.len() {
                a.flush().expect("flushes");
                say(format!("start {i} stopped"), &mut a, &store, t, vec![]);
            }
        }
        let to = std::path::PathBuf::from(std::env::var("RD_OUT").expect("RD_OUT"));
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join(name), out.join("\n")).unwrap();
    }
}

/// A minute a little under the most, and then many changes that the public is not told: kept, and how long it takes.
#[test]
fn near() {
    let mine = Id::new(Scope([0x34; 16]), 1).expect("an id");
    let made = |bytes: usize, unseen: usize| {
        // A cup that is told of to one Soul alone: no reader of the public history is.
        let cup = |w: &mut script::World| {
            let audience = Audience::Of(w.souls[0]);
            let (kind, pose) = (w.kinds["souls:cup"].clone(), script::world::pose(w.rooms[0], None, 5));
            let fields = BTreeMap::from([(1, Value::Uint(1))]);
            vec![(w.rooms[0], audience, Change::Create { node: mine, kind, pose, audience, fields })]
        };
        let (mut w, how, parts) = own(false, 1, 0, &cup);
        let (room, soul) = (w.rooms[0], w.souls[0]);
        let store = Memory::default();
        let mut a = how.open(&store);
        let mut n = 0u64;
        let mut push = |a: &mut Archiver<Over>, p: Vec<u8>| {
            a.push(n, p).expect("archives");
            n += 1;
        };
        for p in parts {
            push(&mut a, p);
        }
        let much = set(room, 200, Value::Bytes(vec![7; bytes]));
        push(&mut a, laid(&mut w, 2 * MINUTE, vec![much]));
        let t = Instant::now();
        for i in 0..unseen {
            let (_, _, c) = set(mine, 201, Value::Bytes(vec![i as u8; 1_000]));
            let at = 2 * MINUTE + SECOND + i as i64;
            push(&mut a, laid(&mut w, at, vec![(mine, Audience::Of(soul), c)]));
        }
        let took = t.elapsed();
        a.publish_open().expect("publishes");
        let left = a.left_out();
        let size = |l: &String| l.split_whitespace().nth(3).and_then(|n| n.parse::<usize>().ok());
        let largest = listed(&store).iter().filter_map(size).max();
        (largest.unwrap_or(0), left.len(), took)
    };
    let half = MOST - (4 << 20);
    let some = made(half, 0).0;
    println!("RD near: {half} bytes make {some}");
    for (gap, unseen) in [(3 << 20, 2_000), (200_000, 2_000), (20_000, 400)] {
        let (size, left, took) = made(half + (MOST - gap - some), unseen);
        println!("RD near: a minute {} under the most, {unseen} unseen changes of 1 KB: left out {left}, {:.1} s", MOST - size.min(MOST), took.as_secs_f64());
    }
}

/// What a start takes that makes one minute anew, `RD_CASE` = `<fork|own>-<set|rows>-<side>-<edits>`: a one-piece ground
/// of side times side squares, changed so many times in one minute, whole (`set`) or a tile of it (`rows`).
#[test]
fn takes() {
    let Ok(case) = std::env::var("RD_CASE") else {
        return;
    };
    let c: Vec<&str> = case.split('-').collect();
    let (side, edits) = (c[2].parse::<i64>().unwrap(), c[3].parse::<i64>().unwrap());
    let mut rows = ground(side, side);
    let whole = encode(&Value::Array(rows.clone())).unwrap().len();
    let lay = |w: &mut script::World| {
        let room = w.rooms[0];
        vec![
            set(room, TILE_SIZE, Value::Uint(TILE as u64 * 1000)),
            set(room, TILES, Value::Array(rows.clone())),
        ]
    };
    let (mut w, how, mut first) = own(c[0].ends_with("blocks"), 1, 0, &lay);
    let (how, t0) = if c[0].starts_with("fork") {
        let (how, head) = forked("takes", &mut w);
        first = vec![head];
        (how, 3_600 * SECOND)
    } else {
        (how, 0)
    };
    let room = w.rooms[0];
    let store = Memory::default();
    let mut a = how.open(&store);
    let mut n = 0u64;
    let mut fed = 0;
    let mut push = |a: &mut Archiver<Over>, p: Vec<u8>| {
        fed += p.len();
        a.push(n, p).expect("archives");
        n += 1;
    };
    for p in first {
        push(&mut a, p);
    }
    let one = |i: u64| set(room, 200, Value::Uint(i));
    push(&mut a, laid(&mut w, t0, vec![one(1)]));
    let before = most_mb();
    let t = Instant::now();
    for i in 0..edits {
        let at = t0 + 2 * MINUTE + SECOND + i * 50 * SECOND / edits;
        let to = tile((i % 9, 1), 100 + i as i32);
        let change = if c[1] == "set" {
            let place = |v: &Value| matches!(v, Value::Array(r) if r[0] == int(i % 9) && r[1] == int(1));
            let ix = rows.iter().position(place).unwrap();
            rows[ix] = to;
            set(room, TILES, Value::Array(rows.clone()))
        } else {
            let (node, field, rows, len) = (room, TILES, vec![to], None);
            (room, Audience::Everyone, Change::Rows { node, field, rows, len })
        };
        push(&mut a, laid(&mut w, at, vec![change]));
    }
    push(&mut a, laid(&mut w, t0 + 4 * MINUTE, vec![one(2)]));
    a.publish_open().expect("publishes");
    let (took, left) = (t.elapsed().as_secs_f64(), a.left_out());
    println!(
        "RD takes {case}: ground {:.1} MB, records {:.1} MB, left out {}, most memory {} MB (before {before}), {took:.1} s, minutes {}",
        whole as f64 / 1e6,
        fed as f64 / 1e6,
        left.len(),
        most_mb(),
        listed(&store).len() - 1
    );
}
