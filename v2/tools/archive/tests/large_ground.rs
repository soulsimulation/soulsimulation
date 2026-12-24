//! A large ground in a world's saved history (`replica::stream::named`, #10197): a bundle names the ground's files in
//! place of its tiles, every file it names is stored, and they hold the ground to the millimetre as it stood; a ground
//! that is not large, and a world from before, are told as they were.

use std::collections::{BTreeMap, BTreeSet};

use archive::{Archiver, fetch, rebuild_bundles, script, stored_bundles};
use directoryd::directory::store::{Memory, Store};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Rest, State,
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

/// Archives `parts` into `store` as a world starting again does, from part 0.
fn started(store: &Memory, w: &World, parts: &[Vec<u8>]) {
    let mut a = Archiver::open(store, PREFIX, &w.header, w.root, w.place()).expect("opens");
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
