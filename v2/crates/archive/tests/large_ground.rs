//! A large ground in a world's saved history (`replica::stream::named`, #10197): a bundle names the ground's files in
//! place of its tiles, every file it names is stored, and they hold the ground to the millimetre as it stood; a ground
//! that is not large, and a world from before, are told as they were.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use archive::{Archiver, Base, bundle_body, fetch, rebuild_bundles, script, stored_bundles};
use directoryd::directory::store::{Memory, Object, Store, When};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Refusal, Rest, State,
};
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::history::events::ClosedKinds;
use replica::ids::{Id, Scope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::stream::far::{Sheet, TILE_SIZE, TILES, large, read_square};
use replica::stream::named::Named;
use replica::world_model::Audience;

const PREFIX: &str = "worlds/large/";
const TILE: i64 = 64;
const CELLS: i64 = 16;
const MINUTE: i64 = 60_000_000;

type At = (i64, i64);

#[path = "large_ground/any_order.rs"]
mod any_order;
#[path = "large_ground/dug.rs"]
mod dug;
#[path = "large_ground/thinned.rs"]
mod thinned;
#[path = "large_ground/too_large.rs"]
mod too_large;

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

fn number(v: &Value) -> i64 {
    match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a number"),
    }
}

/// The tile at `at` of a rolling ground, `up` mm higher.
fn tile(at: At, up: i32) -> Value {
    let step = TILE / CELLS;
    let y = |i: i64, j: i64| {
        let (x, z) = (at.0 * TILE + i * step, at.1 * TILE + j * step);
        ((x.rem_euclid(700) - 350).abs() * 40 + (z.rem_euclid(420) - 210).abs() * 70) as i32 + up
    };
    let points = (0..=CELLS).flat_map(|j| (0..=CELLS).map(move |i| (i, j)));
    let heights = points.flat_map(|(i, j)| y(i, j).to_le_bytes()).collect();
    Value::Array(vec![
        int(at.0),
        int(at.1),
        Value::Bytes(heights),
        Value::Bytes(vec![0; (CELLS * CELLS) as usize]),
    ])
}

/// `wide` by `deep` squares of 4 by 4 tiles.
fn ground(wide: i64, deep: i64) -> Vec<Value> {
    let rows = (0..deep * 4).flat_map(|z| (0..wide * 4).map(move |x| (x - 8, z - 8)));
    rows.map(|at| tile(at, 0)).collect()
}

/// A world with one ground, told entry by entry.
struct World {
    header: Header,
    root: Id,
    kind: Name,
    land: Id,
    next: u64,
    at: i64,
}

impl World {
    /// `blocks`: a world made now, which keeps tiles in blocks.
    fn new(blocks: bool) -> World {
        let w = script::world(0, 0, None);
        let header = match blocks {
            true => w.header.beginning(1).expect("a header"),
            false => w.header.clone(),
        };
        World {
            header,
            root: w.tree.node(w.tree.root()).expect("the root").id(),
            kind: w.kinds["souls:room"].clone(),
            land: Id::new(Scope([0x77; 16]), 1).expect("an id"),
            next: 0,
            at: 0,
        }
    }

    fn place(&self) -> Name {
        script::world(0, 0, None).kinds["souls:place"].clone()
    }

    fn entry(&mut self, after: i64, list: Vec<Change>) -> Effect {
        self.at += after;
        self.next += 1;
        // A node is made by who holds it; the rest of its changes, its end too, are its own.
        let made = |c: &Change| matches!(c, Change::Create { .. });
        let node = match list.iter().any(made) {
            true => self.root,
            false => self.land,
        };
        Effect {
            envelope: Envelope {
                sequence: self.next - 1,
                at: self.at,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(
                list.into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        }
    }

    fn part(&self, e: &Effect) -> Vec<u8> {
        encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.header.hash().to_bytes())),
            (2, Value::Array(vec![e.to_value()])),
        ])))
        .expect("bytes")
    }

    fn create(&self, rows: Vec<Value>) -> Change {
        Change::Create {
            node: self.land,
            kind: self.kind.clone(),
            pose: Pose {
                frame: Frame {
                    node: self.root,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: self.root,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([
                (TILE_SIZE, Value::Uint(TILE as u64 * 1000)),
                (TILES, Value::Array(rows)),
            ]),
        }
    }

    fn set(&self, field: u64, to: Value) -> Change {
        Change::Set {
            node: self.land,
            field,
            to,
            by: None,
        }
    }

    fn rows(&self, rows: Vec<Value>, len: Option<u64>) -> Change {
        Change::Rows {
            node: self.land,
            field: TILES,
            rows,
            len,
        }
    }
}

/// Every ground named in `v`, however deep: the names of its sheets.
fn grounds<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Map(m) => {
            let named = m.len() == 3 && m.get(&1) == Some(&Value::Uint(1));
            match (m.get(&2), m.get(&3)) {
                (Some(Value::Array(s)), Some(Value::Array(b)))
                    if named
                        && b.len() == 4
                        && s.iter()
                            .all(|s| matches!(s, Value::Array(s) if s.len() == 4)) =>
                {
                    out.push(v);
                }
                _ => m.values().for_each(|v| grounds(v, out)),
            }
        }
        Value::Array(a) => a.iter().for_each(|v| grounds(v, out)),
        _ => {}
    }
}

/// The tiles of the ground that `field` names, by place, each file given by `file`.
fn tiles(land: Id, field: &Value, file: &dyn Fn(&[u8]) -> Vec<u8>) -> BTreeMap<At, Value> {
    let Value::Map(m) = field else {
        panic!("a ground named by its files")
    };
    let Value::Array(sheets) = &m[&2] else {
        panic!("its sheets")
    };
    let mut out = BTreeMap::new();
    for s in sheets {
        let Value::Array(s) = s else { panic!("a name") };
        let Value::Bytes(hash) = &s[2] else {
            panic!("a hash")
        };
        let at = (number(&s[0]), number(&s[1]));
        for q in Sheet::read(at, hash, &file(hash)).expect("a sheet").squares {
            let hash = q.hash.to_bytes();
            for row in read_square(land, q.at, &hash, &file(&hash)).expect("a square") {
                let Value::Array(r) = &row else {
                    panic!("a row")
                };
                out.insert((number(&r[0]), number(&r[1])), row);
            }
        }
    }
    out
}

fn by_place(rows: &[Value]) -> BTreeMap<At, Value> {
    let place = |v: &Value| match v {
        Value::Array(r) => (number(&r[0]), number(&r[1])),
        _ => panic!("a row"),
    };
    rows.iter().map(|r| (place(r), r.clone())).collect()
}

/// What `worldd` makes of its store: a finished minute or a day's index that a start before wrote is written over.
#[derive(Clone, Copy)]
struct Again<'a>(&'a Memory);

impl Store for Again<'_> {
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

/// Archives `parts` into `store` as a world starting again does, from part 0.
fn started(store: &Memory, w: &World, parts: &[Vec<u8>]) {
    let mut a = Archiver::open(Again(store), PREFIX, &w.header, w.root, w.place()).expect("opens");
    for (n, p) in parts.iter().enumerate() {
        a.push(n as u64, p.clone()).expect("archives");
    }
    a.flush().expect("flushes");
}

/// A large ground made, raised at one tile a minute on, put back the next, then a still minute's change: each as a part.
fn history(w: &mut World) -> (Vec<Vec<u8>>, Vec<Value>) {
    let rows = ground(8, 7);
    let made = w.entry(1, vec![w.create(rows.clone())]);
    let raised = w.entry(MINUTE, vec![w.rows(vec![tile((3, 3), 500)], None)]);
    let back = w.entry(MINUTE, vec![w.rows(vec![tile((3, 3), 0)], None)]);
    let other = w.entry(MINUTE, vec![w.set(200, Value::Uint(1))]);
    let parts = [made, raised, back, other].map(|e| w.part(&e));
    (parts.into(), rows)
}

#[test]
fn a_saved_minute_names_a_large_ground_and_its_files_hold_it_as_it_stood() {
    let mut w = World::new(true);
    let (parts, rows) = history(&mut w);
    let store = Memory::default();
    started(&store, &w, &parts);
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let bundles = stored_bundles(&store, PREFIX, &fetched).expect("stored");
    assert_eq!(bundles.len(), 4);

    let was = by_place(&rows);
    let mut hill = was.clone();
    hill.insert((3, 3), tile((3, 3), 500));
    let file = |hash: &[u8]| {
        let key = format!("{PREFIX}history/f/{}", to_hex(hash));
        store.get(&key).expect("get").expect("a named file").bytes
    };
    let mut seen = Vec::new();
    for b in &bundles {
        // The tiles alone are 1.3 MB.
        assert!(b.bytes().len() < 20_000, "{} bytes", b.bytes().len());
        let v = decode(b.bytes()).expect("decodes").value;
        let mut named = Vec::new();
        grounds(&v, &mut named);
        assert!(!named.is_empty(), "each says what the ground is");
        for field in named {
            let now = tiles(w.land, field, &file);
            assert!(now == was || now == hill, "the ground as it stood");
            seen.push(now == hill);
        }
    }
    assert!(seen.contains(&true) && seen.contains(&false));

    // Made again from the archive, the same; started again, the same store.
    let again = rebuild_bundles(&fetched, ClosedKinds::default()).expect("made again");
    assert_eq!(again, bundles);
    let before = store.list(PREFIX).expect("lists");
    // 56 squares and their sheets, and the raised square with the sheets that name it.
    let files: BTreeSet<_> = before.iter().filter(|k| k.contains("/f/")).collect();
    assert!((58..=66).contains(&files.len()), "{} files", files.len());
    let store = Memory::default();
    started(&store, &w, &parts);
    assert_eq!(store.list(PREFIX).expect("lists"), before);
}

/// #10197: a world made before there were blocks, turned in the middle of a minute: its minutes until then hold the
/// ground's tiles, the one of the turn begins with them and ends with their names, and those after name them. The same
/// comes out of the log from the start, of an archive that goes on from before the turn, and of one from after it.
#[test]
fn a_world_turned_in_the_middle_of_a_minute_names_its_ground_from_there_on() {
    let mut w = World::new(false);
    let rows = ground(8, 7);
    let turn = Change::Set {
        node: w.root,
        field: replica::tree::F_IN_BLOCKS,
        to: replica::tree::mark(),
        by: None,
    };
    let list = [
        w.entry(1, vec![w.create(rows.clone())]),
        w.entry(MINUTE, vec![w.rows(vec![tile((3, 3), 500)], None)]),
        {
            let mut e = w.entry(1_000_000, vec![turn]);
            e.envelope.node = w.root;
            e
        },
        w.entry(1_000_000, vec![w.rows(vec![tile((4, 4), 700)], None)]),
        w.entry(MINUTE, vec![w.rows(vec![tile((3, 3), 0)], None)]),
        w.entry(MINUTE, vec![w.set(200, Value::Uint(1))]),
    ];
    let parts: Vec<Vec<u8>> = list.iter().map(|e| w.part(e)).collect();
    let store = Memory::default();
    started(&store, &w, &parts);
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let bundles = stored_bundles(&store, PREFIX, &fetched).expect("stored");
    let sizes: Vec<usize> = bundles.iter().map(|b| b.bytes().len()).collect();
    println!("bundles of {sizes:?} bytes");
    assert_eq!(bundles.len(), 4);
    assert!(sizes[0] > 1_000_000 && sizes[1] > 1_000_000, "the tiles");
    assert!(sizes[2] < 20_000 && sizes[3] < 20_000, "the names");

    let was = by_place(&rows);
    let (mut raised, mut both, mut last) = (was.clone(), was.clone(), was.clone());
    raised.insert((3, 3), tile((3, 3), 500));
    for m in [&mut both, &mut last] {
        m.insert((4, 4), tile((4, 4), 700));
    }
    both.insert((3, 3), tile((3, 3), 500));
    let file = |hash: &[u8]| {
        let key = format!("{PREFIX}history/f/{}", to_hex(hash));
        store.get(&key).expect("get").expect("a named file").bytes
    };
    let named = |k: usize| -> Vec<BTreeMap<At, Value>> {
        let v = decode(bundles[k].bytes()).expect("decodes").value;
        let mut out = Vec::new();
        grounds(&v, &mut out);
        out.iter().map(|f| tiles(w.land, f, &file)).collect()
    };
    assert!(named(0).is_empty(), "before the turn");
    let turned = named(1);
    assert!(turned.contains(&raised) && turned.contains(&both));
    assert!(named(2).contains(&both) && named(2).contains(&last));
    assert!(named(3).iter().all(|g| *g == last) && !named(3).is_empty());

    let again = rebuild_bundles(&fetched, ClosedKinds::default()).expect("made again");
    assert_eq!(again, bundles);
    // Closed and opened again at every entry: the same store.
    for stop in 1..parts.len() {
        let store_two = Memory::default();
        started(&store_two, &w, &parts[..stop]);
        started(&store_two, &w, &parts);
        let fetched = fetch(&store_two, PREFIX).expect("fetched");
        let two = stored_bundles(&store_two, PREFIX, &fetched).expect("stored");
        assert_eq!(two, bundles, "opened again after {stop}");
    }
}

/// Every ground that a bundle in `store` names, its tiles read out of the files it names; the kept days' indexes and
/// older copies of an open minute too. A file named and not there fails.
fn all_named(store: &Memory, land: Id) -> Vec<(String, BTreeMap<At, Value>)> {
    let file = |hash: &[u8]| {
        let key = format!("{PREFIX}history/f/{}", to_hex(hash));
        let there = store.get(&key).expect("get");
        there.expect("a file that a bundle names is there").bytes
    };
    let mut out = Vec::new();
    for key in store.list(&format!("{PREFIX}bundles/")).expect("lists") {
        if key.ends_with("/index") {
            continue;
        }
        let stored = store.get(&key).expect("get").expect("listed").bytes;
        let bytes = bundle_body(&stored).expect("inflates");
        assert!(bytes.len() < 40_000, "{key}: {} bytes", bytes.len());
        let mut named = Vec::new();
        let v = decode(&bytes).expect("decodes").value;
        grounds(&v, &mut named);
        for field in named {
            out.push((key.clone(), tiles(land, field, &file)));
        }
    }
    out
}

/// A store that ends the process at a write or a removal, `left` of them on, and says each key it took.
#[derive(Clone, Copy)]
struct Ending<'a> {
    store: &'a Memory,
    left: &'a RefCell<usize>,
    took: &'a RefCell<Vec<String>>,
}

impl Store for Ending<'_> {
    fn get(&self, key: &str) -> Result<Option<Object>, Refusal> {
        self.store.get(key)
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> Result<String, Refusal> {
        self.next(key)?;
        // As `worldd` writes: a finished minute or a day's index that is there already is written over.
        match (when, self.store.get(key)?) {
            (When::Absent, Some(old)) => self.store.put(key, bytes, When::Is(&old.etag)),
            _ => self.store.put(key, bytes, when),
        }
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>, Refusal> {
        self.store.list(prefix)
    }

    fn delete(&self, key: &str) -> Result<(), Refusal> {
        self.next(key)?;
        self.store.delete(key)
    }
}

impl Ending<'_> {
    /// One more write, or the end.
    fn next(&self, key: &str) -> Result<(), Refusal> {
        let mut left = self.left.borrow_mut();
        let Some(now) = left.checked_sub(1) else {
            return Err(Refusal {
                name: "ended",
                detail: key.into(),
            });
        };
        *left = now;
        self.took.borrow_mut().push(key.into());
        Ok(())
    }
}

/// Ended between the files of a ground and the bundle that names them, or in the middle of the files, the store holds no
/// bundle that names a file it does not have; and the next start leaves what a world never ended has.
#[test]
fn an_end_between_the_files_and_their_bundle_leaves_no_name_without_its_file() {
    let mut w = World::new(true);
    let (parts, rows) = history(&mut w);
    let mut hill = by_place(&rows);
    let was = hill.clone();
    hill.insert((3, 3), tile((3, 3), 500));
    let run = |store: &Memory, left: usize| -> (Result<(), Refusal>, Vec<String>) {
        let (left, took) = (RefCell::new(left), RefCell::default());
        let to = Ending {
            store,
            left: &left,
            took: &took,
        };
        let all = || {
            let mut a = Archiver::open(to, PREFIX, &w.header, w.root, w.place())?;
            for (n, p) in parts.iter().enumerate() {
                a.push(n as u64, p.clone())?;
                a.publish_open()?;
            }
            a.flush()
        };
        let end = all();
        (end, took.into_inner())
    };
    // The finished minutes and the files; copies of an open minute come and go.
    let kept = |store: &Memory| {
        let mut keys = store.list(PREFIX).expect("lists");
        keys.retain(|k| !k.contains("/bundles/") || !k.contains('-'));
        let read = |k: String| {
            let bytes = store.get(&k).expect("get").expect("listed").bytes;
            (k, bytes)
        };
        keys.into_iter().map(read).collect::<Vec<_>>()
    };
    let whole = Memory::default();
    let (end, took) = run(&whole, usize::MAX);
    end.expect("archives");
    // Among the files, now and then, and wherever the archiver goes from them to something else or back.
    let file = |n: usize| took[n].contains("/f/");
    let turns: Vec<usize> = (1..took.len())
        .filter(|n| file(*n) || file(*n - 1))
        .filter(|n| file(*n) != file(*n - 1) || n % 20 == 0)
        .collect();
    let bundle_next = |n: &&usize| file(**n - 1) && took[**n].contains("/bundles/");
    assert_eq!(turns.iter().filter(bundle_next).count(), 2, "{turns:?}");
    for left in turns {
        let store = Memory::default();
        let end = run(&store, left).0.expect_err("ended");
        assert_eq!(end.name, "ended");
        let named = all_named(&store, w.land);
        assert!(named.iter().all(|(_, now)| *now == was || *now == hill));
        run(&store, usize::MAX).0.expect("archives");
        all_named(&store, w.land);
        assert!(kept(&store) == kept(&whole), "ended after {left} writes");
    }
}

/// A fork of a world whose room is a ground of `rows`, its checkpoint in a folder of its own.
struct Fork {
    dir: std::path::PathBuf,
    land: Id,
    world: sim::checkpoint::fork::Forked,
    base: Base,
}

impl Fork {
    fn new(name: &str, rows: &[Value]) -> Fork {
        use replica::ids::Version;
        let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut parent = script::World::new();
        parent.header = parent.header.beginning(1).expect("a header");
        let land = parent.room(3, 1);
        let set = |field, to| Change::Set {
            node: land,
            field,
            to,
            by: None,
        };
        let lay = vec![
            set(TILE_SIZE, Value::Uint(TILE as u64 * 1000)),
            set(TILES, Value::Array(rows.to_vec())),
        ];
        let mut mapping = parent.entry(parent.header.zone, vec![]);
        mapping.body = Body::Time(vec![replica::time::TimeEffect::Mapping(
            replica::time::Mapping::new(0, 0, 1, 1).expect("a mapping"),
        )]);
        let lay = parent.entry(land, lay);
        parent.commit(vec![mapping, lay]);
        let version = Version {
            lineage: parent.header.lineage,
            zone: parent.header.zone,
            epoch: parent.header.epoch,
            sequence: parent.tree.next(),
        };
        let mut checkpoints =
            sim::checkpoint::Checkpoints::open(&dir.join("parent"), 1, Default::default())
                .expect("opens");
        checkpoints
            .take(&mut parent.tree, version, 0, b"parent-seed")
            .expect("takes");
        checkpoints.wait().expect("written");
        let world = sim::checkpoint::fork::fork_with_kinds(
            &dir.join("parent"),
            &dir.join("child"),
            sim::checkpoint::fork::Request {
                through: parent.souls[0],
                scope: Scope([0x59; 16]),
                seed: b"child-seed".to_vec(),
                real_us: 59_500_000,
                build: replica::ids::Hash::of(replica::ids::Purpose::Fixture, b"large-ground")
                    .to_bytes(),
                every: 1,
            },
            &parent.header.kinds,
        )
        .expect("forks");
        let at = dir.join("child/ckpt/ckpt-00000000000000000000");
        let bytes = std::fs::read(at).expect("its checkpoint");
        let base = Base::read(world.header.stored(), &bytes).expect("a base");
        Fork {
            dir,
            land,
            world,
            base,
        }
    }

    /// The part that makes `change` at `at`, which the fork has taken.
    fn part(&mut self, at: i64, change: Change) -> Vec<u8> {
        let e = Effect {
            envelope: Envelope {
                sequence: self.world.tree.next(),
                at,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: self.land,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.world.header.hash().to_bytes())),
            (2, Value::Array(vec![e.to_value()])),
        ])))
        .expect("bytes");
        let read = Part::read(&bytes).expect("a part");
        let tree = &mut self.world.tree;
        tree.apply(&self.world.header, &read).expect("applies");
        bytes
    }

    fn rows(&self, rows: Vec<Value>) -> Change {
        Change::Rows {
            node: self.land,
            field: TILES,
            rows,
            len: None,
        }
    }
}

/// A fork's bundle holds the ground more than once. Each names it by its files, as it stood: before an edit in the fork,
/// in the edit's minute both as it was and as it is then, and after it.
#[test]
fn a_forks_bundles_name_a_large_ground_wherever_they_hold_it() {
    let rows = ground(8, 7);
    let mut fork = Fork::new("large-ground-fork", &rows);
    let (land, base) = (fork.land, fork.base.clone());
    let mut hill = by_place(&rows);
    let was = hill.clone();
    hill.insert((3, 3), tile((3, 3), 500));
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).expect("opens");
    a.push(0, fork.world.head.clone()).expect("archives");
    let change = fork.rows(vec![tile((3, 3), 500)]);
    let later = fork.part(2 * MINUTE, change);
    a.push(1, later).expect("archives");
    let still = Change::Set {
        node: land,
        field: 200,
        to: Value::Uint(1),
        by: None,
    };
    let last = fork.part(4 * MINUTE, still);
    a.push(2, last).expect("archives");
    a.flush().expect("flushes");

    let mut seen = BTreeMap::<String, Vec<bool>>::new();
    for (key, now) in all_named(&store, land) {
        assert!(now == was || now == hill, "{key}: the ground as it stood");
        seen.entry(key).or_default().push(now == hill);
    }
    let seen: Vec<Vec<bool>> = seen.into_values().collect();
    assert!(seen.iter().all(|s| s.len() >= 2), "{seen:?}");
    let [before, during, after] = seen.as_slice() else {
        panic!("three minutes: {seen:?}")
    };
    assert!(!before.contains(&true), "{seen:?}");
    assert!(during.contains(&false) && during.contains(&true));
    assert!(!after.contains(&false), "{seen:?}");
    let _ = std::fs::remove_dir_all(&fork.dir);
}

#[test]
fn a_world_from_before_keeps_the_tiles_in_its_history() {
    let mut w = World::new(false);
    let (parts, _) = history(&mut w);
    let store = Memory::default();
    started(&store, &w, &parts[..1]);
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let bundles = stored_bundles(&store, PREFIX, &fetched).expect("stored");
    assert!(bundles.iter().all(|b| b.bytes().len() > 1_000_000));
    let keys = store.list(PREFIX).expect("lists");
    assert!(!keys.iter().any(|k| k.contains("/f/")));
}

/// The copy that is told the entries has the world's ground after each of them, in the one form or the other, whatever
/// way the ground grew or shrank; a start in the middle has the same.
#[test]
fn the_copy_follows_a_ground_that_grows_and_shrinks() {
    let mut w = World::new(true);
    let small = ground(7, 7);
    let more: Vec<Value> = (0..4).map(|x| tile((40 + x, 0), 7)).collect();
    let all = small.len() as u64;
    let steps = vec![
        // Small, and an edit of it: told as it is.
        (vec![w.create(small.clone())], false),
        (vec![w.rows(vec![tile((0, 0), 9)], None)], false),
        // A tile changed and four put on, in one entry: large.
        (
            vec![
                w.rows(vec![tile((1, 0), 9)], None),
                w.rows(more.clone(), Some(all + 4)),
            ],
            true,
        ),
        (vec![w.rows(vec![tile((41, 0), 90)], None)], true),
        (vec![w.set(200, Value::Uint(3))], true),
        // The tiles off again: small. On and changed in one entry: large.
        (vec![w.rows(Vec::new(), Some(all))], false),
        (
            vec![
                w.rows(more.clone(), Some(all + 4)),
                w.rows(vec![tile((2, 0), 9)], None),
            ],
            true,
        ),
        // Another size of tile is no ground a sheet can say, and then the size and the tiles anew.
        (vec![w.set(TILE_SIZE, Value::Uint(32_000))], false),
        (vec![w.set(TILE_SIZE, Value::Uint(64_000))], true),
        // The size and then rows, in one entry: the rows go into tiles, which the copy holds again only then.
        (
            vec![
                w.set(TILE_SIZE, Value::Uint(32_000)),
                w.rows(vec![tile((1, 0), 5)], None),
                w.rows(vec![tile((2, 0), 6), tile((3, 0), 7)], None),
            ],
            false,
        ),
        (
            vec![
                w.rows(vec![tile((4, 0), 8)], None),
                w.set(TILE_SIZE, Value::Uint(64_000)),
                w.rows(vec![tile((5, 0), 9)], None),
            ],
            true,
        ),
        (
            vec![
                w.set(TILE_SIZE, Value::Uint(32_000)),
                w.set(200, Value::Uint(4)),
                w.rows(vec![tile((6, 0), 5)], None),
                w.set(TILE_SIZE, Value::Uint(64_000)),
                w.rows(vec![tile((7, 0), 5)], None),
            ],
            true,
        ),
        (
            vec![
                w.set(TILE_SIZE, Value::Uint(32_000)),
                w.set(TILES, Value::Array(ground(8, 8))),
                w.set(TILE_SIZE, Value::Uint(64_000)),
            ],
            true,
        ),
        (vec![w.set(TILES, Value::Array(small.clone()))], false),
        (vec![w.set(TILES, Value::Array(ground(8, 8)))], true),
        (vec![Change::Remove { node: w.land }], false),
        (vec![w.create(ground(8, 7))], true),
    ];
    let mut world = State::start(w.root, w.place());
    let (mut public, mut named) = (world.clone(), Named::default());
    let mut files: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
    for (step, (list, far)) in steps.into_iter().enumerate() {
        let e = w.entry(1, list);
        world.apply_entry(&w.header, &e).expect("the world's");
        let told = named.told(std::slice::from_ref(&e), &public).expect("told");
        for e in told.as_deref().unwrap_or(std::slice::from_ref(&e)) {
            public.apply_entry(&w.header, e).expect("the copy's");
        }
        files.extend(named.take().into_iter().map(|(h, f)| (h.to_bytes(), f)));
        let Some(now) = world.nodes.get(&w.land) else {
            assert!(!public.nodes.contains_key(&w.land));
            continue;
        };
        assert_eq!(large(&now.fields), far, "step {step}");
        let mut copy = public.clone();
        if far {
            let n = copy.nodes.get_mut(&w.land).expect("the ground");
            let field = n.fields.insert(TILES, now.fields[&TILES].clone());
            let Value::Array(rows) = &now.fields[&TILES] else {
                panic!("tiles")
            };
            let read = tiles(w.land, &field.expect("named"), &|h| files[h].clone());
            assert_eq!(read, by_place(rows), "step {step}");
        }
        assert_eq!(copy.nodes, world.nodes, "step {step}");
        let (mut again, mut start) = (world.clone(), Named::default());
        start.begin(&mut again).expect("begins");
        assert_eq!(again.nodes, public.nodes, "a start at step {step}");
        let there: BTreeSet<_> = start
            .take()
            .into_iter()
            .map(|(h, _)| h.to_bytes())
            .collect();
        assert!(there.iter().all(|h| files.contains_key(h)), "step {step}");
    }
}

/// A large ground is dug while an edge follows the log, which is asked at each look what it has made and mostly has no whole
/// minute then: every file that a minute of it names is there as soon as the minute is, the remake at its first record.
#[test]
fn i12168_the_files_of_a_ground_dug_during_a_start_come_with_their_minute() {
    use archive::live::{Edge, Said};
    let mut w = World::new(true);
    let s = MINUTE / 60;
    let entries = [
        w.entry(1, vec![w.create(ground(8, 7))]),
        w.entry(MINUTE, vec![w.set(200, Value::Uint(1))]),
        w.entry(MINUTE, vec![w.set(200, Value::Uint(2))]),
        // After the start: a new minute, in it the ground is raised at one tile, then something else.
        w.entry(MINUTE, vec![w.set(200, Value::Uint(3))]),
        w.entry(10 * s, vec![w.rows(vec![tile((3, 3), 500)], None)]),
        w.entry(5 * s, vec![w.set(200, Value::Uint(4))]),
        w.entry(MINUTE, vec![w.set(200, Value::Uint(5))]),
    ];
    let parts: Vec<_> = entries.iter().map(|e| w.part(e)).collect();
    let store = Memory::default();
    started(&store, &w, &parts[..3]);

    let mut a = Archiver::open(Again(&store), PREFIX, &w.header, w.root, w.place()).unwrap();
    a.catching_up().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    let mut state = State::start(w.root, w.place());
    state.apply_entry(&w.header, &entries[0]).unwrap();
    let mut edge = Edge::new(state, &w.header, ClosedKinds::default(), None);
    for n in 1..3 {
        edge.feed(n, &parts[n as usize]).unwrap();
    }
    tx.send(Said::Minutes(edge.take(true).unwrap())).unwrap();
    for n in 3..7 {
        edge.feed(n, &parts[n as usize]).unwrap();
        tx.send(Said::Minutes(edge.take(false).unwrap())).unwrap();
    }
    tx.send(Said::Minutes(edge.take(true).unwrap())).unwrap();
    a.push(0, parts[0].clone()).unwrap();
    assert!(all_named(&store, w.land).len() > 5, "the edge's are there");
    for (n, p) in parts.iter().enumerate().skip(1) {
        a.push(n as u64, p.clone()).unwrap();
    }
    a.caught_up().unwrap();
    a.flush().unwrap();
    all_named(&store, w.land);
}
