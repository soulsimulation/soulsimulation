//! A field of tiles in blocks (`replica::tree::blocks`): the open ground's terrain, one record of 86 MB on a square of
//! 4 km, as records of a bounded size under an index. Its form follows from the value alone, an edited tile changes its
//! block, a copy that has the rest fetches only that, and a client's own code still reads the one record it knew.

use replica::apply::Replica;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, FIXTURE_HEADER, Header, Refusal, Rest,
    fixture_bytes,
};
use replica::encode::{Name, Value, decode, encode, encoded_len};
use replica::ids::{Id, Scope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::sync::{ASK_BYTES, Copy, Records, Served};
use replica::tree::{BIG_FIELD, F_IN_BLOCKS, Sealed, Tree, in_blocks, mark};
use replica::world_model::Audience;
use std::collections::BTreeMap;
use std::sync::Arc;

const TILES: u64 = 25;
/// Points along a tile's side, and its heights and classes, as the import writes a terrain tile of 64 m.
const SIDE: i64 = 65;

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

/// A tile at (x, z), its heights from `height` at each point of the world, its classes from the heights' second byte:
/// one kind on flat ground, a few on hills, any on noise.
fn tile(x: i64, z: i64, height: &dyn Fn(i64, i64) -> i64) -> Value {
    let (mut h, mut classes) = (Vec::new(), Vec::new());
    for j in 0..SIDE {
        for i in 0..SIDE {
            let y = height(x * (SIDE - 1) + i, z * (SIDE - 1) + j) as i32;
            h.extend_from_slice(&y.to_le_bytes());
            if i < SIDE - 1 && j < SIDE - 1 {
                classes.push((y >> 8) as u8);
            }
        }
    }
    Value::Array(vec![int(x), int(z), Value::Bytes(h), Value::Bytes(classes)])
}

fn flat(_: i64, _: i64) -> i64 {
    0
}

fn hills(x: i64, z: i64) -> i64 {
    (x * 7 % 400) + (z * 11 % 300) + (x * z) % 13
}

/// Heights that do not pack: every bit of every number drawn anew.
fn noise(x: i64, z: i64) -> i64 {
    let mut n = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (z as u64).rotate_left(32);
    n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    i64::from((n >> 16) as i32)
}

/// A square of tiles, `side` by `side` round the middle, in the import's order.
fn ground(side: i64, height: &dyn Fn(i64, i64) -> i64) -> Value {
    let from = -(side / 2);
    let mut rows = Vec::new();
    for z in from..from + side {
        for x in from..from + side {
            rows.push(tile(x, z, height));
        }
    }
    Value::Array(rows)
}

fn rows(v: &Value) -> &[Value] {
    match v {
        Value::Array(rows) => rows,
        _ => panic!("a field of tiles is a list"),
    }
}

fn map(bytes: &[u8]) -> BTreeMap<u64, Value> {
    match decode(bytes).unwrap().value {
        Value::Map(m) => m,
        _ => panic!("a record is a map"),
    }
}

/// A world with a ground under its root, and a copy that follows it.
struct World {
    replica: Replica,
    header_hash: Vec<u8>,
    seq: u64,
    root: Id,
    ground: Id,
    records: Records,
    copy: Copy,
    /// The parts it was given, a refused one too.
    log: Vec<Vec<u8>>,
}

impl World {
    fn new(audience: Audience, cut: bool, tiles: Value) -> World {
        let mut h = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
        assert!(!h.tiles_in_blocks(), "a header from before there were any");
        if cut {
            h = h.beginning(1).unwrap();
        }
        let (root, kind, header_hash) = (h.zone, h.kinds[0].clone(), h.hash().to_bytes());
        let replica = Replica::start(h.stored()).unwrap();
        let mut w = World {
            replica,
            header_hash,
            seq: 0,
            root,
            ground: Id::new(root.scope(), 10).unwrap(),
            records: Records::default(),
            copy: Copy::default(),
            log: Vec::new(),
        };
        w.create(
            root,
            w.ground,
            kind,
            audience,
            BTreeMap::from([(TILES, tiles)]),
        );
        w
    }

    fn create(
        &mut self,
        parent: Id,
        node: Id,
        kind: Name,
        audience: Audience,
        fields: BTreeMap<u64, Value>,
    ) {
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
            kind,
            pose,
            audience,
            fields,
        };
        self.apply(parent, audience, vec![change]).unwrap();
    }

    fn apply(&mut self, node: Id, audience: Audience, changes: Vec<Change>) -> Result<(), Refusal> {
        self.apply_all(vec![(node, audience, changes)])
    }

    /// One part with an effect for each.
    fn apply_all(&mut self, all: Vec<(Id, Audience, Vec<Change>)>) -> Result<(), Refusal> {
        let (at, many) = (self.seq as i64 * 50_000, all.len() as u64);
        let effect = |sequence, (node, audience, changes): (Id, Audience, Vec<Change>)| Effect {
            envelope: Envelope {
                sequence,
                at,
                cause: Cause::World,
                actor: Actor::World,
                audience,
                node,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        };
        let effects = (self.seq..)
            .zip(all)
            .map(|(sequence, one)| effect(sequence, one).to_value());
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.header_hash.clone())),
            (2, Value::Array(effects.collect())),
        ]));
        self.log.push(encode(&v).unwrap());
        self.replica.apply_bytes(&encode(&v).unwrap())?;
        self.seq += many;
        Ok(())
    }

    fn write(&mut self, rows: Vec<Value>, len: Option<u64>) {
        self.try_write(rows, len).unwrap();
    }

    fn try_write(&mut self, rows: Vec<Value>, len: Option<u64>) -> Result<(), Refusal> {
        let (node, field) = (self.ground, TILES);
        let change = Change::Rows {
            node,
            field,
            rows,
            len,
        };
        self.apply(node, self.audience(), vec![change])
    }

    fn audience(&self) -> Audience {
        let t = self.replica.tree();
        t.node(t.handle(self.ground).unwrap()).unwrap().audience()
    }

    fn tiles(&self) -> Value {
        let t = self.replica.tree();
        t.node(t.handle(self.ground).unwrap()).unwrap().fields()[&TILES].clone()
    }

    /// Seals, and checks the tree's hashes three ways: as kept between changes, as sealed, and worked out from nothing.
    fn seal(&mut self) -> Sealed {
        let t = self.replica.tree_for_seal();
        let kept = t.state_hashes().unwrap();
        assert_eq!(kept, t.state_hashes_whole().unwrap());
        let sealed = t.seal().unwrap();
        assert_eq!(
            kept.into_iter().collect::<BTreeMap<_, _>>(),
            sealed.hashes()
        );
        self.records.keep(&sealed);
        sealed
    }

    /// Seals and syncs the copy: the records it fetched, and their bytes.
    fn follow(&mut self) -> (usize, u64) {
        self.seal();
        let scope = [self.root, self.ground];
        let mut from = Served {
            tree: self.replica.tree(),
            records: &self.records,
        };
        let s = self.copy.sync(&scope, &mut from).unwrap();
        (s.fetched, s.got)
    }

    /// The hash that names the field's record in the ground's.
    fn field_hash(&self) -> Vec<u8> {
        let whole = self.replica.tree().seal_whole().unwrap();
        let k = whole.ids.iter().position(|id| *id == (self.ground, 0));
        let m = map(&whole.nodes[k.unwrap()].1);
        replica::sync::big_field(&m, TILES).unwrap().to_vec()
    }

    fn reopened(&self) -> Tree {
        reopen(&self.replica.tree().seal_whole().unwrap()).unwrap()
    }
}

/// A tree read back from what a checkpoint holds of `sealed`.
fn reopen(sealed: &Sealed) -> Result<Tree, Refusal> {
    let mut all: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
    for (h, b) in &sealed.nodes {
        all.insert(h.to_bytes(), b.clone());
    }
    for (_, h, b) in &sealed.audiences {
        all.insert(h.to_bytes(), b.clone());
    }
    let tops: Vec<_> = sealed
        .audiences
        .iter()
        .map(|(a, h, _)| (*a, h.to_bytes()))
        .collect();
    Tree::unseal(&tops, &mut |h| Ok(all[h].clone()))
}

/// The tree's state hashes when it is read back from a checkpoint, and after a change that makes it hash the ground's
/// node again: what is kept from the reading is what is worked out.
fn same_when_read_back(w: &World) {
    let mut back = w.reopened();
    let now = w.replica.tree().state_hashes_whole().unwrap();
    assert_eq!(back.state_hashes().unwrap(), now);
    assert_eq!(back.state_hashes_whole().unwrap(), now);
    assert_eq!(back.to_state(), w.replica.tree().to_state());
}

#[test]
fn a_ground_is_records_of_a_bounded_size_whatever_its_heights() {
    // 12 by 12 tiles: 9 squares of 4 by 4 when they lie on the squares counted from 0, 16 round the middle (-6 to 5).
    for (name, height) in [
        ("flat", &flat as &dyn Fn(i64, i64) -> i64),
        ("hills", &hills),
        ("noise", &noise),
    ] {
        let tiles = ground(12, height);
        assert!(in_blocks(TILES, &tiles));
        let raw = encoded_len(&tiles);
        let mut w = World::new(Audience::Everyone, true, tiles);
        let sealed = w.seal();
        let most = sealed.nodes.iter().map(|(_, b)| b.len()).max().unwrap();
        let all: usize = sealed.nodes.iter().map(|(_, b)| b.len()).sum();
        println!(
            "{name}: {raw} bytes of tiles, {all} in {} records, the largest {most}",
            sealed.nodes.len()
        );
        // Sixteen tiles of 21 KB that do not pack, and what names them.
        assert!(most < 345_000, "{name}: {most}");
        same_when_read_back(&w);
        assert_eq!(w.tiles(), ground(12, height), "{name}");
    }
}

#[test]
fn rough_ground_is_asked_for_a_frame_at_a_time() {
    // 36 by 36 tiles on their squares: 81 blocks of noise, 27 MB, so indexes of two levels.
    let tiles: Vec<Value> = (0..36 * 36).map(|k| tile(k % 36, k / 36, &noise)).collect();
    let mut w = World::new(Audience::Everyone, true, Value::Array(tiles));
    w.seal();
    let served = |w: &World, ids: &[Id]| -> Vec<Option<Vec<u8>>> {
        use replica::sync::Source;
        let mut from = Served {
            tree: w.replica.tree(),
            records: &w.records,
        };
        let hashes = from.hashes(ids).unwrap();
        hashes
            .into_iter()
            .map(|h| h.map(|h| h.to_bytes()))
            .collect()
    };
    let scope = [w.root, w.ground];
    let hashes = served(&w, &scope);
    let mut copy = Copy::default();
    let mut d = copy.compare(&scope, hashes);
    let (mut most, mut asks) = (0, 0);
    loop {
        let asked = copy.ask(&mut d, replica::sync::wire::RECORDS_MOST);
        if asked.is_empty() {
            break;
        }
        use replica::sync::Source;
        let got = Served {
            tree: w.replica.tree(),
            records: &w.records,
        }
        .records(&asked)
        .unwrap();
        most = most.max(got.iter().map(Vec::len).sum::<usize>());
        asks += 1;
        copy.take(&mut d, &asked, got).unwrap();
    }
    copy.finish(d).unwrap();
    println!("{asks} requests, the largest answer {most} bytes");
    assert!(most as u64 <= ASK_BYTES, "{most}");
    let ground = map(copy.record(&copy.roots()[&w.ground]).unwrap());
    assert!(
        copy.field(&ground, TILES) == Some(w.tiles()),
        "read whole from its blocks"
    );
}

#[test]
fn many_blocks_get_indexes_over_their_indexes() {
    // As many tiles as a square of 8 km has, each of 1.1 KB, so the index's levels are tested and not the packer.
    let small = |x: i64, z: i64| {
        let b = (0..1100).map(|k| ((x * 31 + z * 17 + k) % 251) as u8);
        Value::Array(vec![int(x), int(z), Value::Bytes(b.collect())])
    };
    let tiles: Vec<Value> = (0..126 * 126)
        .map(|k| small(k % 126 - 63, k / 126 - 63))
        .collect();
    let mut w = World::new(Audience::Everyone, true, Value::Array(tiles));
    let sealed = w.seal();
    let mut indexes = 0;
    for (_, b) in &sealed.nodes {
        let m = map(b);
        if replica::tree::is_index(&m) {
            indexes += 1;
            assert!(b.len() < 4096, "an index is {} bytes", b.len());
            assert!(matches!(&m[&10], Value::Array(a) if a.len() <= 64));
        }
    }
    // 32 by 32 blocks, 16 each side of 0; 4 by 4 squares of 8 by 8 of them; one index over those.
    assert_eq!(indexes, 17);
    same_when_read_back(&w);
    // One tile: its block, the index over that, the top one, and the ground's and the root's records.
    w.follow();
    let x = Value::Array(vec![int(5), int(5), Value::Bytes(vec![9; 1100])]);
    w.write(vec![x], None);
    assert_eq!(w.follow().0, 5);
}

#[test]
fn an_edited_tile_sends_its_block_and_an_undo_brings_the_old_records_back() {
    let mut w = World::new(Audience::Everyone, true, ground(20, &hills));
    let (_, first) = w.follow();
    let was = w.field_hash();
    let old = tile(3, 3, &hills);
    w.write(vec![tile(3, 3, &|x, z| hills(x, z) + 500)], None);
    let (fetched, got) = w.follow();
    // The block, the index, the ground's record, the root's.
    assert_eq!(fetched, 4);
    println!("the ground {first} bytes, one tile's edit {got}");
    assert!(got * 10 < first);
    assert_ne!(w.field_hash(), was);
    same_when_read_back(&w);
    w.write(vec![old], None);
    assert_eq!(w.field_hash(), was, "the same tiles, the same records");
    w.follow();
    same_when_read_back(&w);
    let ground = map(w.copy.record(&w.copy.roots()[&w.ground]).unwrap());
    assert!(w.copy.field(&ground, TILES) == Some(w.tiles()));
}

#[test]
fn a_fields_form_follows_from_its_value_alone() {
    // Small enough for one record at 3 tiles (63 KB), in blocks from the fourth on.
    let three: Vec<Value> = (0..3).map(|x| tile(x, 0, &hills)).collect();
    let four: Vec<Value> = (0..4).map(|x| tile(x, 0, &hills)).collect();
    let (small, large) = (Value::Array(three.clone()), Value::Array(four.clone()));
    assert!(encoded_len(&small) < BIG_FIELD && !in_blocks(TILES, &small));
    assert!(in_blocks(TILES, &large));
    let form = |tiles: &Value| {
        let mut w = World::new(Audience::Everyone, true, tiles.clone());
        w.seal();
        w.field_hash()
    };
    let (as_small, as_large) = (form(&small), form(&large));
    for restore in [false, true] {
        let mut w = World::new(Audience::Everyone, true, small.clone());
        // Up over the size, down by the undo, up again and down: sealed at each step, or only at the last.
        for sealed_between in [true, false] {
            for _ in 0..2 {
                w.write(vec![four[3].clone()], Some(4));
                assert_eq!(w.tiles(), large);
                if sealed_between {
                    w.follow();
                }
                assert_eq!(w.field_hash(), as_large, "grown to four tiles");
                if restore {
                    same_when_read_back(&w);
                }
                w.write(Vec::new(), Some(3));
                assert_eq!(w.tiles(), small);
                if sealed_between {
                    w.follow();
                }
                assert_eq!(w.field_hash(), as_small, "back at three tiles");
                if restore {
                    same_when_read_back(&w);
                }
            }
        }
        w.follow();
    }
}

#[test]
fn a_tree_read_back_goes_on_as_the_one_it_was_read_from() {
    let mut w = World::new(Audience::Everyone, true, ground(12, &hills));
    w.seal();
    let mut back = w.reopened();
    let part = |w: &World, change: Change| {
        let e = Effect {
            envelope: Envelope {
                sequence: w.seq,
                at: w.seq as i64 * 50_000,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: w.ground,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        replica::effects::Part::of_effects(w.header_hash.clone(), vec![e]).unwrap()
    };
    let n = rows(&w.tiles()).len() as u64;
    for (rows, len) in [
        (vec![tile(0, 0, &flat)], None),
        (vec![tile(40, 40, &flat), tile(41, 40, &hills)], Some(n + 2)),
        (Vec::new(), Some(n)),
        (vec![tile(0, 0, &hills)], None),
    ] {
        let change = Change::Rows {
            node: w.ground,
            field: TILES,
            rows,
            len,
        };
        let p = part(&w, change.clone());
        back.apply(w.replica.header(), &p).unwrap();
        w.apply(w.ground, Audience::Everyone, vec![change]).unwrap();
        w.seal();
        assert_eq!(
            back.state_hashes().unwrap(),
            w.replica.tree().state_hashes_whole().unwrap()
        );
        // What a seal of the tree read back gives is what a whole one says it holds.
        assert_eq!(
            back.seal().unwrap().hashes(),
            back.seal_whole().unwrap().hashes()
        );
    }
}

/// The entry that turns a world made before there were blocks.
fn turn(w: &World) -> Change {
    Change::Set {
        node: w.root,
        field: F_IN_BLOCKS,
        to: mark(),
        by: None,
    }
}

/// #10197: a world whose header says nothing of blocks is turned by one entry on its root. It holds the same fields to
/// the byte, its ground has the records of a world made in blocks, and every copy of it agrees at every entry: one that
/// follows, one read back from before the turn or after it, and one that takes only the turn's records.
#[test]
fn a_world_made_before_is_turned_by_one_entry() {
    let in_blocks_from_the_start = {
        let mut w = World::new(Audience::Everyone, true, ground(12, &hills));
        w.seal();
        w.field_hash()
    };
    let mut w = World::new(Audience::Everyone, false, ground(12, &hills));
    w.write(vec![tile(1, 1, &flat)], None);
    w.write(vec![tile(1, 1, &hills)], None);
    w.follow();
    let whole = w.field_hash();
    assert_ne!(whole, in_blocks_from_the_start);
    assert!(!w.replica.tree().cuts_fields());
    let header = w.replica.header().clone();
    assert!(!w.replica.tree().tiles_in_blocks(&header));
    let (before, was) = (w.reopened(), w.replica.tree().to_state());

    w.apply(w.root, Audience::Everyone, vec![turn(&w)]).unwrap();
    assert!(w.replica.tree().cuts_fields(), "at the entry itself");
    assert!(w.replica.tree().tiles_in_blocks(&header));
    assert_eq!(w.replica.header().stored(), header.stored());
    let (fetched, got) = w.follow();
    println!("the turn: {fetched} records, {got} bytes");
    assert_eq!(w.field_hash(), in_blocks_from_the_start);
    same_when_read_back(&w);

    // Nothing else is another.
    let mut now = w.replica.tree().to_state();
    let root = now.nodes.get_mut(&w.root).unwrap();
    assert_eq!(
        Arc::make_mut(&mut root.fields).remove(&F_IN_BLOCKS),
        Some(mark())
    );
    assert_eq!(now.nodes, was.nodes);
    assert_eq!(now.links, was.links);

    // What a client holds is the ground, read out of its blocks.
    let held = map(w.copy.record(&w.copy.roots()[&w.ground]).unwrap());
    assert!(w.copy.field(&held, TILES) == Some(w.tiles()));

    // A copy from before the turn takes the same entry, and both go on.
    let mut other = before;
    let set = turn(&w);
    let one = |w: &World, seq: u64, node: Id, change: Change| {
        let e = Effect {
            envelope: Envelope {
                sequence: seq,
                at: seq as i64 * 50_000,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        replica::effects::Part::of_effects(w.header_hash.clone(), vec![e]).unwrap()
    };
    let p = one(&w, w.seq - 1, w.root, set);
    other.apply(&header, &p).unwrap();
    assert!(other.cuts_fields());
    assert_eq!(
        other.state_hashes().unwrap(),
        w.replica.tree().state_hashes_whole().unwrap()
    );
    let mut after = w.reopened();
    let dig = Change::Rows {
        node: w.ground,
        field: TILES,
        rows: vec![tile(2, 2, &flat)],
        len: None,
    };
    let p = one(&w, w.seq, w.ground, dig.clone());
    w.apply(w.ground, Audience::Everyone, vec![dig]).unwrap();
    let (fetched, _) = w.follow();
    assert_eq!(fetched, 4, "the block, the index, the ground's, the root's");
    for t in [&mut other, &mut after] {
        t.apply(&header, &p).unwrap();
        assert_eq!(
            t.state_hashes().unwrap(),
            w.replica.tree().state_hashes_whole().unwrap()
        );
    }
}

/// The turn and a change that is refused in one part: the world is as it was, and is still turned by the next.
#[test]
fn a_refused_turn_leaves_the_world_in_the_form_it_had() {
    let mut w = World::new(Audience::Everyone, false, ground(8, &hills));
    let before = w.seal().hashes();
    let bad = Change::Rows {
        node: w.ground,
        field: TILES,
        rows: vec![tile(90, 90, &flat)],
        len: None,
    };
    let e = w.apply_all(vec![
        (w.root, Audience::Everyone, vec![turn(&w)]),
        (w.ground, Audience::Everyone, vec![bad]),
    ]);
    assert_eq!(e.unwrap_err().name, "rows-not-in-field");
    assert!(!w.replica.tree().cuts_fields());
    assert_eq!(w.seal().hashes(), before);
    w.apply(w.root, Audience::Everyone, vec![turn(&w)]).unwrap();
    assert!(w.replica.tree().cuts_fields());
    assert_ne!(w.seal().hashes(), before);
    // No edit may write the word: `edit.tiles-in-blocks`.
    let (name, _) = replica::fields::world_only(F_IN_BLOCKS).unwrap();
    assert_eq!(name, replica::tree::IN_BLOCKS_REFUSED);
}

#[test]
fn a_refused_part_leaves_the_records_as_they_were() {
    let mut w = World::new(Audience::Everyone, true, ground(8, &hills));
    let before = w.seal().hashes();
    let good = Change::Rows {
        node: w.ground,
        field: TILES,
        rows: vec![tile(1, 1, &flat)],
        len: None,
    };
    let bad = Change::Rows {
        node: w.ground,
        field: TILES,
        rows: vec![tile(90, 90, &flat)],
        len: None,
    };
    let e = w.apply(w.ground, Audience::Everyone, vec![good, bad]);
    assert_eq!(e.unwrap_err().name, "rows-not-in-field");
    assert_eq!(w.seal().hashes(), before);
    // More rows than there are is no length to keep.
    let e = w.try_write(vec![tile(1, 1, &flat)], Some(1_000));
    assert_eq!(e.unwrap_err().name, "rows-not-in-field");
    assert_eq!(w.seal().hashes(), before);
}

/// #10197: a change of rows is made once for all the trees that hold the same fields. A refused part's is not given for
/// what was written since: the tree then holds other fields, where the refused part had them or not.
#[test]
fn a_refused_change_is_not_what_a_later_one_gives() {
    let mut w = World::new(Audience::Everyone, true, ground(8, &hills));
    let (node, field) = (w.ground, TILES);
    let dug = |at| Change::Rows {
        node,
        field,
        rows: vec![tile(at, 1, &flat)],
        len: None,
    };
    let small = |n| Change::Set {
        node,
        field: 24,
        to: int(n),
        by: None,
    };
    for n in 0..4 {
        let e = w.apply(node, Audience::Everyone, vec![dug(n - 2), dug(90)]);
        assert_eq!(e.unwrap_err().name, "rows-not-in-field");
        w.apply(node, Audience::Everyone, vec![small(n)]).unwrap();
        w.apply(node, Audience::Everyone, vec![dug(n - 2)]).unwrap();
        let t = w.replica.tree();
        let now = t.node(t.handle(node).unwrap()).unwrap().fields().clone();
        assert_eq!(now[&24], int(n), "the field set since the refusal");
        assert!(rows(&now[&TILES]).contains(&tile(n - 2, 1, &flat)));
        w.seal();
    }
}

/// #10197: two copies of a world take one land edit, and its undo: they hold one ground, and each one's hashes are those
/// worked out from nothing. So after a small field beside the ground changed, land was laid on and taken off (#10541);
/// and a world that reads the log again, alone, comes to the same records.
#[test]
fn copies_that_take_one_change_share_its_ground_and_hash_alike() {
    let mut w = World::new(Audience::Everyone, true, ground(8, &hills));
    w.seal();
    let mut other = World {
        replica: w.replica.frozen(),
        header_hash: w.header_hash.clone(),
        records: Records::default(),
        copy: Copy::default(),
        log: Vec::new(),
        ..w
    };
    let mut again = w.replica.frozen();
    let one = |a: &World, b: &World| {
        let of = |w: &World| {
            let t = w.replica.tree();
            std::sync::Arc::clone(t.node(t.handle(w.ground).unwrap()).unwrap().shared_fields())
        };
        std::sync::Arc::ptr_eq(&of(a), &of(b))
    };
    // Another test of this process may push the change out between the two, never every time.
    let mut shared = 0;
    for n in 0..20 {
        let was: &dyn Fn(i64, i64) -> i64 = if n % 2 == 0 { &flat } else { &hills };
        let to = vec![tile(1, 1, was), tile(2, -3, was)];
        let len = 64 + n % 3;
        let laid: Vec<Value> = (64..len).map(|k| tile(k as i64, 9, was)).collect();
        for w in [&mut w, &mut other] {
            w.write(to.clone(), None);
            let beside = Change::Set {
                node: w.ground,
                field: 31,
                to: Value::Uint(n),
                by: None,
            };
            w.apply(w.ground, w.audience(), vec![beside]).unwrap();
            w.write(laid.clone(), Some(len));
        }
        shared += usize::from(one(&w, &other));
        assert_eq!(w.tiles(), other.tiles());
        assert_eq!(w.seal().hashes(), other.seal().hashes());
    }
    assert!(shared > 0, "no change was made once for both");
    // The copies are past all but its last changes: it makes the others by itself.
    for part in &other.log {
        again.apply_bytes(part).unwrap();
    }
    let sealed = again.tree_for_seal().seal().unwrap();
    assert_eq!(sealed.hashes(), other.seal().hashes());
}

/// #10197: the copies of a world share one ground, and an edit gives those that take it another. One that reads on, on
/// another thread, while the edit and its undo land has the old ground, whole, to the end.
#[test]
fn a_copy_that_reads_on_while_an_edit_lands_has_the_old_ground_whole() {
    let mut w = World::new(Audience::Everyone, true, ground(14, &hills));
    let was = w.tiles();
    w.seal();
    let before = w.field_hash();
    let old = w.replica.tree().frozen();
    let ground_id = w.ground;
    let fields = |t: &Tree| {
        let n = t.node(t.handle(ground_id).unwrap()).unwrap();
        std::sync::Arc::clone(n.shared_fields())
    };
    let shared = fields(&old);
    assert!(std::sync::Arc::ptr_eq(&shared, &fields(w.replica.tree())));
    let (reading, landed) = (
        std::sync::atomic::AtomicBool::new(false),
        std::sync::atomic::AtomicBool::new(false),
    );
    std::thread::scope(|s| {
        use std::sync::atomic::Ordering::SeqCst;
        let reader = s.spawn(|| {
            let mut times = 0;
            loop {
                // Whether the last edit had landed before this look: then the look is the last.
                let last = landed.load(SeqCst);
                let n = old.node(old.handle(ground_id).unwrap()).unwrap();
                assert_eq!(n.fields()[&TILES], was, "look {times}");
                times += 1;
                reading.store(true, SeqCst);
                if last {
                    return times;
                }
            }
        });
        while !reading.load(SeqCst) && !reader.is_finished() {
            std::thread::yield_now();
        }
        for k in 0..6 {
            // Three tiles of three blocks, there and back.
            let height = |x: i64, z: i64| hills(x, z) + if k % 2 == 0 { 5_000 } else { 0 };
            let at = [(-7, -7), (0, 0), (6, 6)];
            w.write(at.map(|(x, z)| tile(x, z, &height)).to_vec(), None);
        }
        landed.store(true, SeqCst);
        assert!(reader.join().unwrap() > 1);
    });
    // The world took every edit, the last undoing the one before; the copy never saw any.
    assert_eq!(w.tiles(), was);
    w.seal();
    assert_eq!(w.field_hash(), before);
    w.write(vec![tile(0, 0, &flat)], None);
    assert_ne!(w.tiles(), was);
    let held = fields(&old);
    assert_eq!(held[&TILES], was);
    assert!(std::sync::Arc::ptr_eq(&shared, &held));
}

#[test]
fn an_index_and_its_blocks_have_their_nodes_audience() {
    let kind = {
        let r = Replica::start(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
        r.header().kinds[0].clone()
    };
    // The ground everyone's, and on it a thing of one group's with a field of tiles of its own.
    let mut w = World::new(Audience::Everyone, true, ground(8, &hills));
    let group = Audience::Of(Id::new(Scope([9; 16]), 1).unwrap());
    let thing = Id::new(w.root.scope(), 11).unwrap();
    let theirs = ground(8, &noise);
    w.create(
        w.ground,
        thing,
        kind,
        group,
        BTreeMap::from([(TILES, theirs)]),
    );
    let sealed = w.seal();
    let of = |a: Audience| match a {
        Audience::Everyone => Value::Map(BTreeMap::from([(1, Value::Uint(1))])),
        Audience::Of(id) => Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id.to_value())])),
    };
    let (mut public, mut private) = (0, 0);
    for ((_, b), (id, _)) in sealed.nodes.iter().zip(&sealed.ids) {
        let want = if *id == thing {
            group
        } else {
            Audience::Everyone
        };
        assert_eq!(map(b)[&5], of(want));
        if *id == thing {
            private += 1;
        } else {
            public += 1;
        }
    }
    assert!(private >= 6 && public >= 6, "{private} and {public}");
    // A copy of what everyone may have is told of no record of the group's: its scope is the root and the ground.
    w.follow();
    let theirs: Vec<Vec<u8>> = sealed
        .nodes
        .iter()
        .zip(&sealed.ids)
        .filter(|(_, (id, _))| *id == thing)
        .map(|((h, _), _)| h.to_bytes())
        .collect();
    let reached = w.copy.reach().unwrap();
    assert!(theirs.iter().all(|h| !reached.contains(h)));
    for h in &reached {
        let text = replica::encode::to_hex(w.copy.record(h).unwrap());
        assert!(
            theirs
                .iter()
                .all(|t| !text.contains(&replica::encode::to_hex(t)))
        );
    }
    same_when_read_back(&w);
}

#[test]
fn a_checkpoint_from_before_blocks_stays_in_its_form() {
    let mut old = World::new(Audience::Everyone, false, ground(8, &hills));
    let sealed = old.seal();
    let m = map(&sealed.nodes[sealed.ids.iter().position(|(_, n)| *n == TILES).unwrap()].1);
    assert!(
        m.contains_key(&6) && !replica::tree::is_index(&m),
        "one record, as it was"
    );
    let mut back = old.reopened();
    assert_eq!(
        back.state_hashes().unwrap(),
        old.replica.tree().state_hashes_whole().unwrap()
    );
    // And after a change to the ground: the hashes the older build would give, and logged.
    let e = Effect {
        envelope: Envelope {
            sequence: old.seq,
            at: old.seq as i64 * 50_000,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: old.ground,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Rows {
                node: old.ground,
                field: TILES,
                rows: vec![tile(0, 0, &flat)],
                len: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let p = replica::effects::Part::of_effects(old.header_hash.clone(), vec![e]).unwrap();
    back.apply(old.replica.header(), &p).unwrap();
    old.write(vec![tile(0, 0, &flat)], None);
    assert_eq!(
        back.state_hashes().unwrap(),
        old.seal()
            .audiences
            .iter()
            .map(|(a, h, _)| (*a, *h))
            .collect::<Vec<_>>()
    );
}

#[test]
fn what_a_client_stores_of_a_copy_is_a_copy_again() {
    let mut w = World::new(Audience::Everyone, true, ground(12, &hills));
    w.follow();
    let named = w.field_hash();
    // As a client's own code reads it: one record, the field in its key 6.
    let one = w.copy.record_whole(&named).unwrap();
    let m = map(&one);
    assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![1, 5, 6]);
    assert!(matches!(&m[&6], Value::Map(f) if f[&TILES] == w.tiles()));
    // Every other record as it is.
    for h in w.copy.roots().values() {
        assert_eq!(w.copy.record_whole(h).as_deref(), w.copy.record(h));
    }
    // It stores what it reads, walking down keys 0 and 10, and gives it to a new copy record by record.
    let mut stored: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
    let mut todo: Vec<Vec<u8>> = w.copy.roots().values().cloned().collect();
    while let Some(h) = todo.pop() {
        let b = w.copy.record_whole(&h).unwrap();
        let m = map(&b);
        let bytes = |v: &Value| match v {
            Value::Bytes(b) => b.clone(),
            _ => panic!("a hash"),
        };
        if let Some(Value::Array(a)) = m.get(&10) {
            todo.extend(a.iter().map(bytes));
        }
        if let Some(Value::Array(a)) = m.get(&0) {
            todo.extend(a.iter().map(|p| bytes(&rows(p)[1])));
        }
        stored.insert(h, b);
    }
    let mut again = Copy::default();
    let scope: Vec<Id> = w.copy.roots().keys().copied().collect();
    let roots = w.copy.roots().values().cloned().map(Some).collect();
    let mut d = again.compare(&scope, roots);
    loop {
        let asked = again.ask(&mut d, 64);
        if asked.is_empty() {
            break;
        }
        let got = asked.iter().map(|h| stored[h].clone()).collect();
        again.take(&mut d, &asked, got).unwrap();
    }
    again.finish(d).unwrap();
    assert_eq!(again.reach().unwrap(), w.copy.reach().unwrap());
    assert_eq!(again.held_bytes(), w.copy.held_bytes());
    // The client writes its store anew once it is twice what it is told the copy holds. It stored the field whole.
    let (told, store) = (
        w.copy.held_whole_bytes(),
        stored.values().map(Vec::len).sum::<usize>() as u64,
    );
    assert!(
        told >= store && told < 2 * store,
        "{told} told, {store} stored"
    );
    assert!(w.copy.held_bytes() * 10 < store, "packed");
    // One tile other than the world's is not the record asked for.
    let mut other = m;
    let Some(Value::Map(f)) = other.get_mut(&6) else {
        panic!("its fields")
    };
    f.insert(TILES, ground(12, &flat));
    let mut c = Copy::default();
    let mut d = c.compare(&[w.ground], vec![Some(named.clone())]);
    let asked = c.ask(&mut d, 64);
    let e = c.take(&mut d, &asked, vec![encode(&Value::Map(other)).unwrap()]);
    assert_eq!(e.unwrap_err().name, "sync-hash");
}

#[test]
fn a_block_that_is_gone_is_let_go() {
    let mut w = World::new(Audience::Everyone, true, ground(8, &hills));
    w.follow();
    let n = rows(&w.tiles()).len() as u64;
    let far: Vec<Value> = (0..16)
        .map(|k| tile(80 + k % 4, 80 + k / 4, &hills))
        .collect();
    w.write(far, Some(n + 16));
    let sealed = w.seal();
    let given: Vec<Vec<u8>> = sealed
        .nodes
        .iter()
        .zip(&sealed.ids)
        .filter(|(_, (id, k))| *id == w.ground && *k != 0 && *k != TILES)
        .map(|((h, _), _)| h.to_bytes())
        .collect();
    assert_eq!(given.len(), 1, "the new block");
    let served = |w: &World| {
        use replica::sync::Source;
        let mut from = Served {
            tree: w.replica.tree(),
            records: &w.records,
        };
        from.records(&given).map(drop).map_err(|e| e.name)
    };
    assert_eq!(served(&w), Ok(()));
    w.follow();
    w.write(Vec::new(), Some(n));
    w.follow();
    assert_eq!(
        served(&w),
        Ok(()),
        "kept a while for a sync still under way"
    );
    // Past every window a replaced record is kept for, with nothing changed but a small field.
    for k in 0..replica::sync::SMALL_SEALS + 2 {
        let change = Change::Set {
            node: w.ground,
            field: 1,
            to: Value::Uint(k),
            by: None,
        };
        w.apply(w.ground, Audience::Everyone, vec![change]).unwrap();
        let sealed = w.replica.tree_for_seal().seal().unwrap();
        w.records.keep(&sealed);
    }
    assert_eq!(served(&w), Err("sync-unknown-hash"));
    w.follow();
}

/// A field whose blocks lay in one square of 8 by 8 has the same record at its top as under it once it grows past that
/// square: the index over the first blocks. A world that has kept a grown ground longer than a replaced record is kept
/// still answers whoever joins it.
#[test]
fn a_ground_that_grows_past_its_first_square_is_given_to_who_joins_later() {
    let small = |x: i64, z: i64| {
        let b = (0..1100).map(|k| ((x * 31 + z * 17 + k) % 251) as u8);
        Value::Array(vec![int(x), int(z), Value::Bytes(b.collect())])
    };
    let first = (0..32 * 32).map(|k| small(k % 32, k / 32));
    let mut w = World::new(Audience::Everyone, true, Value::Array(first.collect()));
    w.seal();
    let top = w.field_hash();
    w.write(vec![small(32, 0)], Some(32 * 32 + 1));
    let grown = w.seal();
    assert_ne!(w.field_hash(), top);
    assert!(
        grown.nodes.iter().any(|(h, _)| h.to_bytes() == top),
        "the index that was the field's record is under it now"
    );
    for _ in 0..replica::sync::SMALL_SEALS + 2 {
        let sealed = w.replica.tree_for_seal().seal().unwrap();
        w.records.keep(&sealed);
    }
    assert!(w.copy.roots().is_empty(), "a copy that joins now");
    w.follow();
    let ground = map(w.copy.record(&w.copy.roots()[&w.ground]).unwrap());
    assert!(w.copy.field(&ground, TILES) == Some(w.tiles()));
}
