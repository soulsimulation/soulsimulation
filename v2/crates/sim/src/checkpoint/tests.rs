//! Checkpoints (K5, #2669). Each `aN_` test is one acceptance box; A1's and A5's timings are the `restart` bench
//! (`v2/tools/bench`). Run with `cargo test -p sim checkpoint -- --nocapture` to see what each saw.

use super::{Blobs, Checkpoints, First, replay, restore};
use crate::log::crc32c;
use replica::effects::{FIXTURE_HEADER, FIXTURES, Header, Part, Refusal, fixture_bytes};
use replica::encode::Name;
use replica::ids::{Scope, Version};
use replica::tree::Tree;
use std::fs;
use std::path::{Path, PathBuf};

fn header() -> Header {
    Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
}

fn part_bytes(name: &str) -> Vec<u8> {
    fixture_bytes(FIXTURES.iter().find(|(n, _)| *n == name).unwrap().1).unwrap()
}

fn root_kind(h: &Header) -> Name {
    h.kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap()
        .clone()
}

/// The tree after the base part and then `name` (the base alone for `0-base`).
fn tree(h: &Header, name: &str) -> Tree {
    let mut t = Tree::start(h.zone, root_kind(h));
    t.apply(h, &Part::read(&part_bytes("0-base")).unwrap())
        .unwrap();
    if name != "0-base" {
        t.apply(h, &Part::read(&part_bytes(name)).unwrap()).unwrap();
    }
    t
}

fn take(
    c: &mut Checkpoints,
    t: &mut Tree,
    h: &Header,
    record: u64,
    seed: &[u8],
) -> Result<(), Refusal> {
    let v = Version {
        lineage: Scope(h.lineage.0),
        zone: h.zone,
        epoch: 1,
        sequence: t.next(),
    };
    c.take(t, v, record, seed)
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("souls-k5-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn a4_every_fixture_comes_back_with_its_state_and_its_state_hashes() {
    let h = header();
    for (name, _) in FIXTURES {
        let d = dir(&format!("a4-{name}"));
        let mut t = tree(&h, name);
        let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
        take(&mut c, &mut t, &h, 2, b"seed").unwrap();
        c.wait().unwrap();
        let before = t.seal().unwrap().hashes();
        let mut r = restore(&d).unwrap().expect("a checkpoint");
        assert!(r.rejected.is_empty());
        assert_eq!(
            r.tree.to_state(),
            t.to_state(),
            "{name}: the state comes back"
        );
        let after = r.tree.seal().unwrap();
        assert!(
            after.nodes.is_empty(),
            "{name}: a restored tree has every hash"
        );
        assert_eq!(
            after.hashes(),
            before,
            "{name}: the state hashes, public and private apart"
        );
        assert_eq!((r.root.record, r.root.seed.as_slice()), (2, &b"seed"[..]));
        println!(
            "{name}: {} audiences, public state hash {}",
            before.len(),
            before.values().next().unwrap()
        );
        fs::remove_dir_all(&d).unwrap();
    }
}

#[test]
fn a_restart_replays_the_log_after_its_checkpoint() {
    let h = header();
    let d = dir("replay");
    let log = vec![part_bytes("0-base"), part_bytes("4-set")];
    let mut t = Tree::start(h.zone, root_kind(&h));
    replay(&mut t, &h, &log[..1], 0).unwrap();
    let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
    take(&mut c, &mut t, &h, 1, b"").unwrap();
    c.wait().unwrap();
    replay(&mut t, &h, &log, 1).unwrap();
    let mut r = restore(&d).unwrap().unwrap();
    assert_eq!(replay(&mut r.tree, &h, &log, r.root.record).unwrap(), 1);
    assert_eq!(r.tree.to_state(), t.to_state());
    let hashes = t.seal().unwrap().hashes();
    assert_eq!(r.tree.seal().unwrap().hashes(), hashes);
    // Sealed a node at a time, the hashes are those of the same tree hashed whole.
    assert_eq!(tree(&h, "4-set").seal().unwrap().hashes(), hashes);
    fs::remove_dir_all(&d).unwrap();
}

/// #10936: the first checkpoint stays beside the last two until it is let go, and the next one written deletes it. With
/// nobody to keep it, it goes as any other does.
#[test]
fn the_first_checkpoint_stays_until_it_is_let_go() {
    let h = header();
    for kept in [false, true] {
        let d = dir(&format!("first-{kept}"));
        let first = First::default();
        let keeper = kept.then(|| first.clone());
        let mut c = Checkpoints::open_keeping(&d, 1, Blobs::default(), keeper).unwrap();
        let mut t = tree(&h, "0-base");
        let mut after = |record: u64| -> Vec<u64> {
            take(&mut c, &mut t, &h, record, b"").unwrap();
            c.wait().unwrap();
            super::listed(&d).unwrap().iter().map(|(n, _)| *n).collect()
        };
        assert_eq!(after(0), [0]);
        assert_eq!(after(1), [1, 0]);
        for record in 2..5 {
            let mut want = vec![record, record - 1];
            want.extend(kept.then_some(0));
            assert_eq!(after(record), want, "kept: {kept}");
        }
        first.let_go();
        assert_eq!(after(5), [5, 4], "let go, the next one written deletes it");
        drop(c);
        fs::remove_dir_all(&d).unwrap();
    }
}

#[test]
fn a2_checkpoints_come_by_amount_of_log_and_a_still_hour_writes_nothing() {
    let h = header();
    let d = dir("a2");
    let mut t = tree(&h, "0-base");
    let mut c = Checkpoints::open(&d, 4096, Blobs::default()).unwrap();
    // An hour of ticks at 20 a second with nothing changing: nothing reaches the log, so nothing is due.
    for _ in 0..20 * 3600 {
        if c.due() {
            take(&mut c, &mut t, &h, 1, b"").unwrap();
        }
    }
    let s = c.wait().unwrap();
    let files = fs::read_dir(&d).unwrap().count();
    println!(
        "A2: a still hour (72,000 ticks): {} checkpoints, {} bytes, {files} files",
        s.taken, s.bytes
    );
    assert_eq!((s.taken, s.bytes, files), (0, 0, 0));
    // Log bytes, and only log bytes, bring one: 4,095 do not, 4,096 do.
    c.appended(4095);
    assert!(!c.due());
    c.appended(1);
    assert!(c.due());
    take(&mut c, &mut t, &h, 1, b"").unwrap();
    assert!(!c.due());
    assert!(c.wait().unwrap().bytes > 0);
    drop(c);
    fs::remove_dir_all(&d).unwrap();
}

/// Two checkpoints: record 1 after the base, record 2 after `4-set`. Returns the newer file's path.
fn two(d: &Path) -> PathBuf {
    let h = header();
    let mut t = tree(&h, "0-base");
    let mut c = Checkpoints::open(d, 1, Blobs::default()).unwrap();
    take(&mut c, &mut t, &h, 1, b"").unwrap();
    t.apply(&h, &Part::read(&part_bytes("4-set")).unwrap())
        .unwrap();
    take(&mut c, &mut t, &h, 2, b"").unwrap();
    c.wait().unwrap();
    d.join(format!("ckpt-{:020}", 2))
}

#[test]
fn a3_a_flipped_byte_is_rejected_by_name_and_the_one_before_is_used() {
    // A byte flipped anywhere: the file's checksum names it.
    let d = dir("a3-crc");
    let newer = two(&d);
    let mut b = fs::read(&newer).unwrap();
    let mid = b.len() / 2;
    b[mid] ^= 0x01;
    fs::write(&newer, &b).unwrap();
    let r = restore(&d).unwrap().unwrap();
    println!(
        "A3: flipped byte {mid} of 2: rejected {:?}; restored record {}",
        r.rejected, r.root.record
    );
    assert_eq!(r.rejected.len(), 1);
    assert_eq!(r.rejected[0].1.name, "checkpoint-crc");
    assert_eq!(r.root.record, 1);
    fs::remove_dir_all(&d).unwrap();

    // A byte flipped inside a record, the checksum made whole again: the record's hash names it.
    let d = dir("a3-hash");
    let newer = two(&d);
    let mut b = fs::read(&newer).unwrap();
    let end = b.len() - 4;
    b[end - 1] ^= 0x01; // the last byte of the last record held
    let sum = crc32c(0, &b[..end]).to_le_bytes();
    b[end..].copy_from_slice(&sum);
    fs::write(&newer, &b).unwrap();
    let r = restore(&d).unwrap().unwrap();
    println!(
        "A3: flipped inside a record of 2: rejected {:?}; restored record {}",
        r.rejected, r.root.record
    );
    assert_eq!(r.rejected.len(), 1);
    assert_eq!(r.rejected[0].1.name, "checkpoint-hash");
    assert_eq!(r.root.record, 1);
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_last_two_are_kept() {
    let h = header();
    let d = dir("two");
    let mut t = tree(&h, "0-base");
    let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
    for record in 1..=4 {
        take(&mut c, &mut t, &h, record, b"").unwrap();
    }
    c.wait().unwrap();
    let mut names: Vec<String> = fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [format!("ckpt-{:020}", 3), format!("ckpt-{:020}", 4)]
    );
    drop(c);
    fs::remove_dir_all(&d).unwrap();
}

/// #8770: the last checkpoint taken not yet written, the next one waits for it, and each time is counted; written, it
/// does not.
#[test]
#[cfg(debug_assertions)]
fn w8770_a_checkpoint_is_busy_until_the_last_is_on_the_disk() {
    let h = header();
    let d = dir("busy");
    let mut t = tree(&h, "0-base");
    let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
    assert!(!c.busy(), "none taken yet");
    c.progress().hold_writer(true);
    take(&mut c, &mut t, &h, 1, b"").unwrap();
    assert!(c.busy() && c.busy());
    c.progress().hold_writer(false);
    c.wait().unwrap();
    assert!(!c.busy());
    let s = c.stats();
    assert_eq!((s.taken, s.written, s.held_busy), (1, 1, 2));
    drop(c);
    fs::remove_dir_all(&d).unwrap();
}

/// #8788: a writer whose thread panicked has failed, by name: the checkpoint it had holds no later one up, the next
/// taken says why, and a wait for it ends.
#[test]
#[cfg(debug_assertions)]
fn w8788_a_writer_that_panicked_is_not_busy_and_says_so() {
    let h = header();
    let d = dir("broken");
    let mut t = tree(&h, "0-base");
    let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
    c.progress().break_writer();
    take(&mut c, &mut t, &h, 1, b"").unwrap();
    assert!(c.wait().is_err(), "the wait ends");
    assert!(!c.busy());
    let s = c.stats();
    assert_eq!((s.taken, s.written, s.held_busy), (1, 0, 0));
    let why = take(&mut c, &mut t, &h, 2, b"").unwrap_err();
    assert_eq!(why.name, "checkpoint-failed");
    assert!(why.detail.contains("the writer stopped"), "{why}");
    drop(c);
    fs::remove_dir_all(&d).unwrap();
}

/// The world the fixture's base makes under `h`, and its node's field of `n` tiles of 4 KiB, a part a tick.
fn with_tiles(h: &Header, t: &mut Tree, n: u64) {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::encode::Value;
    let mut effects = Part::read(&part_bytes("4-set")).unwrap().effects;
    effects.truncate(1);
    let row = |k| {
        let bytes = Value::Bytes(vec![7; 4096]);
        Value::Array(vec![Value::Uint(k), Value::Uint(0), bytes])
    };
    let e = &mut effects[0];
    e.envelope.sequence = t.next();
    e.events = None;
    e.body = Body::Changes(vec![ChangeRec {
        change: Change::Set {
            node: e.envelope.node,
            field: 90,
            to: Value::Array((0..n).map(row).collect()),
            by: None,
        },
        rest: Default::default(),
    }]);
    let part = Part::of_effects(h.hash().to_bytes(), effects).unwrap();
    t.apply(h, &part).unwrap();
}

fn base(h: &Header) -> Tree {
    let mut t = Tree::start(h.zone, root_kind(h));
    let effects = Part::read(&part_bytes("0-base")).unwrap().effects;
    let part = Part::of_effects(h.hash().to_bytes(), effects).unwrap();
    t.apply(h, &part).unwrap();
    t
}

/// #10197: a world stays in the form its header says it was made in through every checkpoint and start of this build,
/// with a field of tiles laid before the first of them or after; a tree that began from a checkpoint hashes as the one
/// that went on.
#[test]
fn a_world_stays_in_the_form_its_header_says_through_its_checkpoints() {
    for h in [header(), header().beginning(1).unwrap()] {
        for laid_at in [1, 2] {
            let in_blocks = h.tiles_in_blocks();
            let d = dir(&format!("form-{in_blocks}-{laid_at}"));
            let mut t = base(&h);
            let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
            for record in 1..5 {
                if record >= laid_at {
                    with_tiles(&h, &mut t, 100 + record);
                }
                take(&mut c, &mut t, &h, record, b"").unwrap();
                c.wait().unwrap();
                // A start from it, and what both do next.
                let mut r = restore(&d).unwrap().unwrap();
                assert_eq!(r.root.record, record);
                with_tiles(&h, &mut r.tree, 200);
                let mut on = t.frozen();
                with_tiles(&h, &mut on, 200);
                assert_eq!(r.tree.cuts_fields(), in_blocks, "{record}");
                assert_eq!(
                    r.tree.seal().unwrap().hashes(),
                    on.seal_whole().unwrap().hashes(),
                    "{record}"
                );
            }
            drop(c);
            fs::remove_dir_all(&d).unwrap();
        }
    }
}

/// #10197: a world made before there were blocks and turned since stays turned through every checkpoint and start, under
/// the header it was made with; the checkpoint from before the turn reads as it was, and the log from there turns it.
#[test]
fn a_turned_world_stays_turned_through_its_checkpoints() {
    use replica::effects::{Body, Change, ChangeRec};
    let h = header();
    assert!(!h.tiles_in_blocks());
    let turn = |t: &mut Tree| {
        let mut effects = Part::read(&part_bytes("4-set")).unwrap().effects;
        effects.truncate(1);
        let e = &mut effects[0];
        e.envelope.sequence = t.next();
        e.envelope.node = h.zone;
        e.events = None;
        e.body = Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: h.zone,
                field: replica::tree::F_IN_BLOCKS,
                to: replica::tree::mark(),
                by: None,
            },
            rest: Default::default(),
        }]);
        let part = Part::of_effects(h.hash().to_bytes(), effects).unwrap();
        t.apply(&h, &part).unwrap();
    };
    let d = dir("turned");
    let mut t = base(&h);
    with_tiles(&h, &mut t, 100);
    let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
    take(&mut c, &mut t, &h, 1, b"").unwrap();
    c.wait().unwrap();
    let mut before = restore(&d).unwrap().unwrap();
    assert!(!before.tree.cuts_fields());
    let was = t.to_state();
    turn(&mut t);
    turn(&mut before.tree);
    for record in 2..5 {
        take(&mut c, &mut t, &h, record, b"").unwrap();
        c.wait().unwrap();
        let mut r = restore(&d).unwrap().unwrap();
        assert_eq!((r.root.record, r.tree.cuts_fields()), (record, true));
        let mut now = r.tree.to_state();
        now.nodes.get_mut(&h.zone).unwrap().fields = was.nodes[&h.zone].fields.clone();
        if record == 2 {
            assert_eq!(now.nodes, was.nodes);
        }
        for tree in [&mut r.tree, &mut before.tree, &mut t] {
            with_tiles(&h, tree, 100 + record);
        }
        let hashes = t.seal_whole().unwrap().hashes();
        assert_eq!(r.tree.seal().unwrap().hashes(), hashes);
        assert_eq!(before.tree.seal_whole().unwrap().hashes(), hashes);
    }
    drop(c);
    fs::remove_dir_all(&d).unwrap();
}

/// A checkpoint that lacks a block of a field, or holds one with other bytes, is passed over by name for the one
/// before; when no other is kept, the world does not start on less than its ground.
#[test]
fn a_checkpoint_with_a_block_missing_or_damaged_is_passed_over_by_name() {
    use replica::encode::{Value, decode, encode};
    let h = header().beginning(1).unwrap();
    let map = |b: &[u8]| match decode(b).unwrap().value {
        Value::Map(m) => m,
        _ => panic!("a record is a map"),
    };
    for (what, name) in [
        ("missing", "checkpoint-missing"),
        ("damaged", "checkpoint-hash"),
    ] {
        let d = dir(&format!("block-{what}"));
        let mut t = base(&h);
        let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
        take(&mut c, &mut t, &h, 1, b"").unwrap();
        with_tiles(&h, &mut t, 100);
        take(&mut c, &mut t, &h, 2, b"").unwrap();
        c.wait().unwrap();
        drop(c);
        let newer = d.join(format!("ckpt-{:020}", 2));
        let b = fs::read(&newer).unwrap();
        let mut root = map(&b[..b.len() - 4]);
        let Some(Value::Array(records)) = root.get_mut(&5) else {
            panic!("the records are root field 5")
        };
        // A block: rows (key 15), and no hashes below it.
        let block = |r: &Value| match r {
            Value::Array(p) => matches!(&p[1], Value::Bytes(b) if map(b).contains_key(&15)),
            _ => false,
        };
        let at = records.iter().position(block).expect("a block");
        if what == "missing" {
            records.remove(at);
        } else if let Value::Array(p) = &mut records[at]
            && let Value::Bytes(b) = &mut p[1]
        {
            let last = b.len() - 1;
            b[last] ^= 1;
        }
        let mut b = encode(&Value::Map(root)).unwrap();
        let sum = crc32c(0, &b).to_le_bytes();
        b.extend_from_slice(&sum);
        fs::write(&newer, &b).unwrap();
        let r = restore(&d).unwrap().unwrap();
        assert_eq!(r.root.record, 1, "{what}");
        assert_eq!(r.rejected.len(), 1);
        assert_eq!(r.rejected[0].1.name, name);
        fs::remove_file(d.join(format!("ckpt-{:020}", 1))).unwrap();
        let e = restore(&d).err().expect("no other checkpoint");
        println!("{what}: {}: {}", e.name, e.detail);
        fs::remove_dir_all(&d).unwrap();
    }
}

/// The root record is read whole too (#5211's rule for a node's record): a key this build does not read, or a seed
/// its keeper refuses, passes the checkpoint over by name for the one before. Neither is read in part.
#[test]
fn a_root_key_or_a_seed_this_build_does_not_read_passes_the_checkpoint_over() {
    use replica::encode::{Value, decode, encode};
    let d = dir("root-key");
    let newer = two(&d);
    let b = fs::read(&newer).unwrap();
    let Value::Map(mut root) = decode(&b[..b.len() - 4]).unwrap().value else {
        panic!("a root record is a map")
    };
    root.insert(8, Value::Uint(1));
    let mut b = encode(&Value::Map(root)).unwrap();
    let sum = crc32c(0, &b).to_le_bytes();
    b.extend_from_slice(&sum);
    fs::write(&newer, &b).unwrap();
    let r = restore(&d).unwrap().unwrap();
    assert_eq!(r.rejected.len(), 1);
    let (_, why) = &r.rejected[0];
    assert_eq!(why.name, "checkpoint-root-bad");
    assert!(why.detail.contains("key 8"), "{}", why.detail);
    assert_eq!(
        super::FORMAT,
        2,
        "a root of keys 1 to 7, and a tree's fields of tiles in blocks: a key more is another format"
    );
    assert_eq!(r.root.record, 1);
    fs::remove_dir_all(&d).unwrap();

    let d = dir("seed");
    let h = header();
    let mut t = tree(&h, "0-base");
    let mut c = Checkpoints::open(&d, 1, Blobs::default()).unwrap();
    take(&mut c, &mut t, &h, 1, b"old").unwrap();
    take(&mut c, &mut t, &h, 2, b"new").unwrap();
    c.wait().unwrap();
    drop(c);
    let unread = || Refusal {
        name: "seed-unread",
        detail: "a later build's seed".into(),
    };
    let r = super::restore_checked(&d, &|seed| match seed == b"new" {
        true => Err(unread()),
        false => Ok(()),
    })
    .unwrap()
    .unwrap();
    assert_eq!((r.root.record, r.root.seed.as_slice()), (1, &b"old"[..]));
    assert_eq!(r.rejected.len(), 1);
    assert_eq!(r.rejected[0].1.name, "seed-unread");
    assert_eq!(
        restore(&d).unwrap().unwrap().root.record,
        2,
        "with no keeper asked, the newest"
    );
    let none = super::restore_checked(&d, &|_| Err(unread()));
    assert_eq!(none.err().unwrap().name, "checkpoint-none-good");
    fs::remove_dir_all(&d).unwrap();
}
