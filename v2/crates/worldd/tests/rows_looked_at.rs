//! #10197: a change of a few rows of a large field, a land edit of a wide ground, is asked in its tick whether it turned
//! a part of a thing ([`worldd::swing::Turning::committed`]). The answer is found where the field stands: a copy of the
//! ground of a world 4 km a side is 86 MB, and took 55 to 67 ms with everybody in the world waiting.
//!
//! Its own test binary: the allocator below counts what one thread asks for while it watches.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;

use replica::apply::Replica;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, FIXTURE_HEADER, Header, Part, Rest,
    fixture_bytes,
};
use replica::encode::{Name, Value, encode, encoded_len};
use replica::ids::Id;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::{Value as Json, parse};
use replica::world_model::Audience;
use worldd::swing::Turning;

/// Counts the bytes asked for on a thread while `WATCH` is set there.
struct Counting;

thread_local! {
    static WATCH: Cell<bool> = const { Cell::new(false) };
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed straight to the system allocator; the bookkeeping allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if WATCH.with(Cell::get) {
            ASKED.with(|a| a.set(a.get() + layout.size()));
        }
        // SAFETY: the caller's contract for `alloc` is the system allocator's.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes `f` asks for on this thread.
fn asked(f: impl FnOnce()) -> usize {
    ASKED.with(|a| a.set(0));
    WATCH.with(|w| w.set(true));
    f();
    WATCH.with(|w| w.set(false));
    ASKED.with(Cell::get)
}

/// The ground's tiles, the entry a thing names, and the field a door's leaf turns by.
const TILES: u64 = 25;
const ENTRY: u64 = 27;
const OPEN: u64 = 6;
const DOOR: &str = include_str!("../../../../content/kinds/doors/door.json");

/// A tile of the open ground, 64 m a side, as large as the import writes it.
fn tile(x: u64, height: u8) -> Value {
    Value::Array(vec![
        Value::Uint(x),
        Value::Uint(0),
        Value::Bytes(vec![height; 65 * 65 * 4]),
        Value::Bytes(vec![0; 64 * 64]),
    ])
}

struct World {
    replica: Replica,
    kind: Name,
    seq: u64,
}

impl World {
    /// Applies `changes` of `node` as one tick, and gives that tick's effects.
    fn tick(&mut self, node: Id, changes: Vec<Change>) -> Vec<Effect> {
        let rec = |change| ChangeRec {
            change,
            rest: Rest::new(),
        };
        let e = Effect {
            envelope: Envelope {
                sequence: self.seq,
                at: self.seq as i64 * 50_000,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(changes.into_iter().map(rec).collect()),
            events: None,
            rest: Rest::new(),
        };
        let header = self.replica.header().hash().to_bytes();
        let part = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header)),
            (2, Value::Array(vec![e.to_value()])),
        ]));
        let part = Part::read(&encode(&part).unwrap()).unwrap();
        self.replica.apply(&part).unwrap();
        self.seq += 1;
        vec![e]
    }

    fn create(&mut self, parent: Id, node: Id, fields: BTreeMap<u64, Value>) {
        let pose = Pose {
            frame: Frame {
                node: parent,
                slot: None,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: parent,
                height: 0,
            },
        };
        let change = Change::Create {
            node,
            kind: self.kind.clone(),
            pose,
            audience: Audience::Everyone,
            fields,
        };
        self.tick(parent, vec![change]);
    }
}

#[test]
fn rows_of_a_large_field_are_looked_at_where_they_stand() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let (root, kind) = (header.zone, header.kinds[0].clone());
    let mut w = World {
        replica: Replica::start(header.stored()).unwrap(),
        kind,
        seq: 0,
    };
    let id = |n| Id::new(root.scope(), n).unwrap();
    let (ground, door) = (id(10), id(11));
    let tiles = Value::Array((0..64).map(|x| tile(x, 0)).collect());
    let whole = encoded_len(&tiles);
    w.create(root, ground, BTreeMap::from([(TILES, tiles)]));
    let named = Value::Text(Name::new("eden:door").unwrap());
    w.create(root, door, BTreeMap::from([(ENTRY, named)]));
    let kinds = Json::Obj(vec![("eden:door".into(), parse(DOOR).unwrap())]);
    let mut turning = Turning::default();
    turning.start(&kinds, w.replica.tree());

    // A hill: two tiles of the ground.
    let hill = Change::Rows {
        node: ground,
        field: TILES,
        rows: vec![tile(3, 7), tile(4, 7)],
        len: None,
    };
    let effects = w.tick(ground, vec![hill]);
    let bytes = asked(|| turning.committed(&kinds, w.replica.tree(), &effects, 50_000));
    println!("a change of 2 rows of a field of {whole} bytes: {bytes} bytes asked for");
    assert!(whole > 1 << 20, "a large field");
    assert!(
        bytes < 1024,
        "{bytes} bytes asked for, of a field of {whole}"
    );
    assert!(turning.drawn.is_empty(), "no part turned");

    // A door that opens is still seen, and a tick is counted at all: what turns is written down.
    let open = Change::Set {
        node: door,
        field: OPEN,
        to: Value::Uint(1),
        by: None,
    };
    let effects = w.tick(door, vec![open]);
    let bytes = asked(|| turning.committed(&kinds, w.replica.tree(), &effects, 100_000));
    assert!(bytes > 0, "the allocator counts");
    assert_eq!(turning.drawn.len(), 1, "its leaf is drawn turning");
}
