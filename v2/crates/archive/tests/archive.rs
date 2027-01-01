//! V3's acceptance (#2712) on W8's in-memory store: restore from archive objects alone (A1), bundles made again equal
//! the stored ones (A2), no words in objects or bundles (A4), and entry one of V18's corpus decodes (A5). The run
//! against an S3-compatible stand-in over HTTP is `cargo run -p archive -- prove` (`v2/docs/archive.md`).

use archive::script::{self, SAID};
use archive::{
    Archiver, Segment, fetch, rebuild_bundles, restore, state_hash, stored_bundles, words,
    words_in_bundle, words_in_object,
};
use directoryd::directory::store::{Memory, Object, Store, Tag, When, md5};
use replica::effects::{Header, Refusal, schema_hash};
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::history::Bundle;
use replica::history::timeline::Timeline;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

const PREFIX: &str = "worlds/test/";

/// A small world over two world days: ticks a second apart for twelve minutes (three windows), then a few the next
/// day; small objects so there are several. Returns the store and the live state hash.
fn recorded() -> (Memory, String) {
    let store = Memory::default();
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        3,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    for t in (0..720u64).chain(86_400..86_430) {
        script::tick(&mut w, t * 20, 5, 7 * 20);
    }
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let mut a = Archiver::open(&store, PREFIX, &w.header, root, kind).expect("opens");
    a.packer.set_target(20_000);
    for (n, p) in queue.borrow_mut().drain(..).enumerate() {
        a.push(n as u64, p).expect("archives");
    }
    a.flush().expect("flushes");
    (store, state_hash(&mut w.tree).expect("hash"))
}

/// An archiver of the world `root` (of `kind`) on `store`, with small objects.
fn opened<'a>(
    store: &'a Memory,
    header: &Header,
    root: replica::ids::Id,
    kind: &Name,
) -> Archiver<&'a Memory> {
    let mut a = Archiver::open(store, PREFIX, header, root, kind.clone()).expect("opens");
    a.packer.set_target(20_000);
    a
}

/// #9795: what the packer keeps in memory is bounded, told by a count and not by megabytes: over two days' parts its
/// open object is under the target after every one, holds exactly the records no closed object has, and is let go each
/// time it closes. `worldd` says the same count in `health.json`, which the nightly memory run reads.
#[test]
fn i9795_the_open_object_is_let_go_each_time_it_closes() {
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        3,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    for t in (0..720u64).chain(86_400..86_430) {
        script::tick(&mut w, t * 20, 5, 7 * 20);
    }
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let store = Memory::default();
    let mut a = opened(&store, &w.header, root, &kind);
    let (mut held, mut let_go) = (0, 0);
    for (n, p) in queue.borrow_mut().drain(..).enumerate() {
        let (n, len) = (n as u64, p.len() as u64);
        a.push(n, p).expect("archives");
        let (records, bytes) = a.packer.open_records();
        assert!(bytes < 20_000, "part {n}: {bytes} bytes held");
        assert_eq!(records, n + 1 - a.durable_cursor(), "part {n}");
        if bytes != held + len {
            let_go += 1;
        }
        held = bytes;
    }
    assert!(let_go > 2, "{let_go} objects closed");
    a.flush().expect("flushes");
    assert_eq!(a.packer.open_records(), (0, 0), "nothing held at the end");
}

/// #6761: a placed world whose log the compactor cut past its first closed object. Its archive, reopened and fed from
/// the cut's first part (one its closed objects already hold), first brings its public history there from them: the
/// store ends byte for byte as that of a world archived in one run. Without that, the bundler would meet the cut's
/// first part with no state before it, and stop.
#[test]
fn i6761_an_archive_fed_from_a_cut_log_publishes_as_one_never_reopened() {
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        3,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    for t in (0..720u64).chain(86_400..86_430) {
        script::tick(&mut w, t * 20, 5, 7 * 20);
    }
    let parts = queue.borrow_mut().drain(..).collect::<Vec<_>>();
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let whole = Memory::default();
    let mut a = opened(&whole, &w.header, root, &kind);
    for (n, p) in parts.iter().enumerate() {
        a.push(n as u64, p.clone()).expect("archives");
    }
    a.flush().expect("flushes");
    let contents = |store: &Memory| {
        store
            .keys()
            .into_iter()
            .map(|k| {
                let bytes = store.get(&k).expect("get").expect("there").bytes;
                (k, bytes)
            })
            .collect::<Vec<_>>()
    };

    // The first run's objects: it stops unflushed (killed) partway, after several closed; its open object is lost.
    // Its public writes are left out: the resumed run must make the whole public history from the objects alone.
    let killed = || {
        let store = Memory::default();
        let mut packer =
            archive::Packer::open(&store, PREFIX, w.header.stored(), root, kind.clone())
                .expect("opens");
        packer.set_target(20_000);
        for (n, p) in parts.iter().enumerate().take(parts.len() / 2) {
            packer.push(n as u64, p.clone()).expect("archives");
        }
        store
    };
    let cut = killed();
    let reach = opened(&cut, &w.header, root, &kind).durable_cursor();
    // The log cut where an object closed after the first, or partway through the next: the cut's note, a part its
    // closed objects hold.
    let f = fetch(&cut, PREFIX).expect("fetched");
    assert!(f.segments.len() > 2, "several closed objects");
    let boundary = f.segments[1].first + f.segments[1].records.len() as u64;
    assert!(
        f.segments[2].records.len() > 3 && boundary + 3 <= reach,
        "{boundary} {reach}"
    );

    // Fed from the cut with no resume: the bundler has no state before it.
    let mut a = opened(&cut, &w.header, root, &kind);
    let refused = (boundary..parts.len() as u64)
        .try_for_each(|n| a.push(n, parts[n as usize].clone()))
        .expect_err("no state before the cut");
    assert_eq!(refused.name, "sequence-gap", "{refused:?}");
    drop(a);

    // A cut past the closed objects' reach is a gap, refused by name before anything is published.
    let mut a = opened(&cut, &w.header, root, &kind);
    let gap = a.resume_public(reach + 1).expect_err("past the reach");
    assert_eq!(gap.name, "archive-gap");

    // Resumed: brought to the cut from the closed objects, then fed on from the log.
    let want = contents(&whole);
    assert!(want.iter().any(|(k, _)| k.contains("bundles/")));
    for from in [boundary, boundary + 3] {
        let cut = killed();
        let mut a = opened(&cut, &w.header, root, &kind);
        a.resume_public(from).expect("resumes");
        for n in from..parts.len() as u64 {
            a.push(n, parts[n as usize].clone()).expect("archives");
        }
        a.flush().expect("flushes");
        let got = contents(&cut);
        assert_eq!(
            got.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            want.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            "from part {from}"
        );
        for ((k, a), (_, b)) in got.iter().zip(&want) {
            assert!(a == b, "from part {from}: {k} differs from the one run's");
        }
    }
}

#[test]
fn a1_a_world_rebuilt_from_archive_objects_alone_reaches_the_recorded_hash() {
    let (store, live) = recorded();
    let f = fetch(&store, PREFIX).expect("fetched");
    assert!(f.manifests.len() == 2, "two days, two manifests");
    assert!(f.segments.len() > 2, "several objects");
    let mut tree = restore(&f).expect("restored");
    assert_eq!(state_hash(&mut tree).expect("hash"), live);
}

#[test]
fn a2_bundles_made_again_from_the_archive_equal_the_stored_ones() {
    let (store, _) = recorded();
    let f = fetch(&store, PREFIX).expect("fetched");
    let stored = stored_bundles(&store, PREFIX, &f).expect("stored");
    let again = rebuild_bundles(&f, Default::default()).expect("made again");
    assert!(
        stored.len() >= 4,
        "three windows the first day, one the next"
    );
    let h = |b: &[Bundle]| b.iter().map(|b| to_hex(&b.hash())).collect::<Vec<_>>();
    assert_eq!(h(&stored), h(&again));
}

#[test]
fn a4_objects_and_bundles_hold_text_references_and_no_words() {
    let (store, _) = recorded();
    let keys = store.keys();
    let (mut objects, mut bundles, mut refs) = (0, 0, 0);
    for k in &keys {
        let bytes = store.get(k).expect("get").expect("there").bytes;
        if k.contains("archive/obj/") {
            assert_eq!(
                words_in_object(&bytes, &SAID).expect("scans"),
                Vec::<String>::new(),
                "{k}"
            );
            let body = Segment::body(&bytes).expect("body");
            refs += replica::audience::references(&decode(&body).expect("cbor").value).len();
            for r in Segment::read(&bytes).expect("object").records {
                refs += replica::audience::references(&decode(&r).expect("cbor").value).len();
            }
            objects += 1;
        } else if k.contains("bundles/") && !k.ends_with("/index") {
            let bytes = archive::bundle_body(&bytes).expect("inflates");
            assert_eq!(
                words_in_bundle(&bytes, &SAID).expect("scans"),
                Vec::<String>::new(),
                "{k}"
            );
            refs += replica::audience::references(&decode(&bytes).expect("cbor").value).len();
            bundles += 1;
        }
    }
    assert!(
        objects > 0 && bundles > 0 && refs > 0,
        "{objects} {bundles} {refs}"
    );
    // The scan finds words when they are there.
    let planted = format!("xx{}xx", SAID[0]);
    let v = replica::encode::Value::Map(
        [
            (21, script::reference(0)),
            (
                23,
                replica::encode::Value::Bytes(SAID[0].as_bytes().to_vec()),
            ),
        ]
        .into(),
    );
    assert_eq!(words(&v, planted.as_bytes(), &SAID).len(), 2);
}

/// Entry one of V18's corpus: `v2/tools/check/corpus/entries/1`.
const ENTRY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/check/corpus/entries/1"
);

fn hex(path: &str) -> Vec<u8> {
    let t = std::fs::read_to_string(format!("{ENTRY}/{path}")).expect("the corpus file");
    let t: String = t.split_whitespace().collect();
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).expect("hex"))
        .collect()
}

fn line<'a>(sheet: &'a str, key: &str) -> &'a str {
    sheet
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}: ")))
        .unwrap_or_else(|| panic!("entry.txt lacks {key}"))
}

#[test]
fn a5_corpus_entry_one_decodes() {
    let sheet = std::fs::read_to_string(format!("{ENTRY}/entry.txt")).expect("entry.txt");
    let seg = Segment::read(&hex("segment.hex")).expect("the segment decodes");
    let header = Header::read(&seg.header).expect("its header");
    assert_eq!(line(&sheet, "build"), to_hex(&header.build));
    assert_eq!(line(&sheet, "schema"), to_hex(&header.schema));
    assert_eq!(line(&sheet, "schema"), to_hex(&schema_hash().to_bytes()));
    let kinds: Vec<&str> = header.kinds.iter().map(|k| k.as_str()).collect();
    assert_eq!(line(&sheet, "kinds"), kinds.join(" "));
    // Replayed from the root the sheet names, the segment reaches the state hash it names.
    let (root, kind) = (line(&sheet, "root"), line(&sheet, "root kind"));
    let root =
        replica::effects::read_id(&decode(&hex_str(root)).expect("an id").value).expect("an id");
    let mut tree =
        replica::tree::Tree::start(root, replica::encode::Name::new(kind).expect("a kind"));
    sim::checkpoint::replay(&mut tree, &header, &seg.records, 0).expect("replays");
    assert_eq!(
        line(&sheet, "state hash"),
        state_hash(&mut tree).expect("hash")
    );
    let bundle = Bundle::read(&hex("bundle.hex")).expect("the bundle decodes");
    assert_eq!(bundle.header, header.hash().to_bytes());
    assert!(bundle.records() > 0);
    assert_eq!(line(&sheet, "bundle sha256"), to_hex(&bundle.hash()));
}

fn hex_str(t: &str) -> Vec<u8> {
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).expect("hex"))
        .collect()
}

// W3c: a real filtered fork, not a sequence-adjusted empty world.
fn w3c_fork(
    tag: &str,
) -> (
    std::path::PathBuf,
    sim::checkpoint::fork::Forked,
    archive::Base,
) {
    use replica::encode::Value;
    use replica::ids::{Scope, Version};
    let root = std::env::temp_dir().join(format!("w3c-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let mut parent = script::World::new();
    let extra = replica::world_model::parse_kinds(
        r#"{1: "archive:world", 2: "place", 11: ["souls:room"]}"#,
    )
    .unwrap();
    let root_kind = Name::new(extra.keys().next().unwrap()).unwrap();
    parent.rules.kinds.extend(extra);
    let Value::Map(mut header) = decode(parent.header.stored()).unwrap().value else {
        panic!("header");
    };
    let Value::Array(kinds) = header.get_mut(&6).unwrap() else {
        panic!("kinds");
    };
    kinds.push(Value::Text(root_kind.clone()));
    parent.header = Header::read(&replica::encode::encode(&Value::Map(header)).unwrap()).unwrap();
    parent.tree = replica::tree::Tree::start(parent.header.zone, root_kind);
    parent.room(10, 3);
    let principal = parent.souls[0];
    let mut mapping = parent.entry(parent.header.zone, vec![]);
    mapping.body = replica::effects::Body::Time(vec![replica::time::TimeEffect::Mapping(
        replica::time::Mapping::new(0, 0, 1, 1).unwrap(),
    )]);
    parent.commit(vec![mapping]);
    let version = Version {
        lineage: parent.header.lineage,
        zone: parent.header.zone,
        epoch: parent.header.epoch,
        sequence: parent.tree.next(),
    };
    let mut checkpoints =
        sim::checkpoint::Checkpoints::open(&root.join("parent"), 1, Default::default()).unwrap();
    checkpoints
        .take(&mut parent.tree, version, 0, b"parent-seed")
        .unwrap();
    checkpoints.wait().unwrap();
    let fork = sim::checkpoint::fork::fork_with_kinds(
        &root.join("parent"),
        &root.join("child"),
        sim::checkpoint::fork::Request {
            through: principal,
            scope: Scope([0x59; 16]),
            seed: b"child-seed".to_vec(),
            real_us: 59_500_000,
            build: replica::ids::Hash::of(replica::ids::Purpose::Fixture, b"archive-test")
                .to_bytes(),
            every: 1,
        },
        &parent.header.kinds,
    )
    .unwrap();
    let bytes = std::fs::read(root.join("child/ckpt/ckpt-00000000000000000000")).unwrap();
    let base = archive::Base::read(fork.header.stored(), &bytes).unwrap();
    assert!(base.tree().unwrap().next() > 0);
    assert_eq!(base.record, 0);
    let initial = base.tree().unwrap();
    assert!(
        initial
            .node(initial.root())
            .unwrap()
            .kind()
            .as_str()
            .starts_with("archive:world@"),
        "real pinned non-place root"
    );
    assert!(!fork.bodies.is_empty(), "the real fork filters bodies");
    (root, fork, base)
}
fn w3c_change(
    header: &Header,
    tree: &mut replica::tree::Tree,
    at: i64,
    body: replica::effects::Body,
) -> Vec<u8> {
    use replica::effects::{Actor, Cause, Effect, Envelope};
    use replica::encode::{Value, encode};
    use replica::world_model::Audience;
    let effect = Effect {
        envelope: Envelope {
            sequence: tree.next(),
            at,
            node: header.zone,
            audience: Audience::Everyone,
            cause: Cause::World,
            actor: Actor::World,
        },
        body,
        events: Some(vec![replica::effects::Event {
            name: Name::new("archive:changed").unwrap(),
            fields: Default::default(),
            changes: vec![0],
            rest: Default::default(),
        }]),
        rest: Default::default(),
    };
    let bytes = encode(&Value::Map(
        [
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ]
        .into(),
    ))
    .unwrap();
    tree.apply(header, &replica::effects::Part::read(&bytes).unwrap())
        .unwrap();
    bytes
}
fn w3c_set(header: &Header, tree: &mut replica::tree::Tree, at: i64, value: u64) -> Vec<u8> {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::encode::Value;
    w3c_change(
        header,
        tree,
        at,
        Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: header.zone,
                field: 77,
                to: Value::Uint(value),
                by: None,
            },
            rest: Default::default(),
        }]),
    )
}

fn w3c_append(fork: &mut sim::checkpoint::fork::Forked, raw: &[u8]) -> u64 {
    let n = fork.log.append(raw.to_vec()).unwrap();
    fork.log.wait_durable(n + 1).unwrap();
    n
}
fn w3c_checkpoint(
    root: &std::path::Path,
    fork: &mut sim::checkpoint::fork::Forked,
) -> archive::Base {
    let version = replica::ids::Version {
        sequence: fork.tree.next(),
        ..fork.version
    };
    let at = fork.log.durable_at();
    fork.checkpoints
        .take_at(
            &mut fork.tree,
            version,
            at.record,
            Some((at, &fork.minter)),
            b"later-seed",
        )
        .unwrap();
    fork.checkpoints.wait().unwrap();
    archive::Base::read(
        fork.header.stored(),
        &std::fs::read(root.join(format!("child/ckpt/ckpt-{:020}", at.record))).unwrap(),
    )
    .unwrap()
}

#[test]
fn w3c_initial_fork_base_matches_newest_checkpoint_and_complete_source() {
    let (scratch, mut fork, original) = w3c_fork("initial-base");
    let input = sim::recorder::record(1, &[sim::recorder::Input::Time { real: 1 }]).unwrap();
    w3c_append(&mut fork, &input);
    let raw = w3c_set(&fork.header, &mut fork.tree, 60_000_000, 7);
    w3c_append(&mut fork, &raw);
    let newest = w3c_checkpoint(&scratch, &mut fork);
    let recovered = sim::log::recover(&std::fs::read(scratch.join("child/log")).unwrap()).unwrap();
    let selected = archive::Base::initial_fork(
        &original.header,
        &original.checkpoint,
        &newest.checkpoint,
        &recovered,
    )
    .unwrap();
    assert_eq!(selected, original);
    assert_eq!(selected.record, 0);
    assert!(newest.record > 0);
    let mut missing = recovered.clone();
    missing.first = 1;
    missing.records.remove(0);
    assert_eq!(
        archive::Base::initial_fork(
            &original.header,
            &original.checkpoint,
            &newest.checkpoint,
            &missing
        )
        .unwrap_err()
        .name,
        "archive-source-missing"
    );
    // A kind that neither the header pins nor the world defines (#9805).
    let mut nodes = fork.tree.to_state().nodes.into_values();
    let kind = nodes.find(|n| n.parent.is_some()).unwrap().kind;
    let Value::Map(mut fewer) = Header::read(&original.header).unwrap().to_value() else {
        panic!("a header is a map");
    };
    let Some(Value::Array(kinds)) = fewer.get_mut(&6) else {
        panic!("a header has its kinds");
    };
    kinds.retain(|k| *k != Value::Text(kind.clone()));
    let refused = archive::Base::initial_fork(
        &encode(&Value::Map(fewer)).unwrap(),
        &original.checkpoint,
        &newest.checkpoint,
        &recovered,
    )
    .unwrap_err();
    assert_eq!(refused.name, "archive-base-mismatch");
    assert!(refused.detail.contains("definition pin"), "{refused:?}");
    let mut changed = original.checkpoint.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    assert!(
        archive::Base::initial_fork(&original.header, &changed, &newest.checkpoint, &recovered)
            .is_err()
    );
    // A valid K5 with unlogged state cannot replace proof of the exact canonical boundary.
    w3c_set(&fork.header, &mut fork.tree, 61_000_000, 9);
    let mismatched = w3c_checkpoint(&scratch, &mut fork);
    assert_eq!(
        archive::Base::initial_fork(
            &original.header,
            &original.checkpoint,
            &mismatched.checkpoint,
            &recovered
        )
        .unwrap_err()
        .name,
        "archive-source-mismatch"
    );
}

#[test]
fn w3c_actual_fork_base_physical_inputs_restart_store_only_and_rolling_seek() {
    use replica::encode::{Value, encode};
    use replica::history::{DAY, public_snapshot};
    use replica::views::Redactions;
    let (_scratch, mut fork, base) = w3c_fork("restore");
    let store = Memory::default();
    let mut archive = Archiver::open_based(&store, PREFIX, &base).unwrap();
    let before = base.tree().unwrap().next();
    assert_eq!(archive.push(1, vec![0]).unwrap_err().name, "archive-gap");
    let mut wrong_header = base.header.clone();
    wrong_header[0] ^= 1;
    assert!(archive::Base::read(&wrong_header, &base.checkpoint).is_err());
    let mut wrong_checkpoint = base.checkpoint.clone();
    let last = wrong_checkpoint.len() - 1;
    wrong_checkpoint[last] ^= 1;
    assert!(archive::Base::read(&base.header, &wrong_checkpoint).is_err());
    let first = replica::effects::Part::read(&fork.head).unwrap();
    assert_eq!(
        first.effects[0].envelope.sequence, before,
        "the genuine first fork part follows its sealed base"
    );
    archive.push(0, fork.head.clone()).unwrap();
    let input = encode(&Value::Map(
        [
            (0, Value::Text(Name::new("souls:input").unwrap())),
            (1, Value::Uint(7)),
            (2, Value::Array(vec![])),
        ]
        .into(),
    ))
    .unwrap();
    assert!(sim::recorder::is_input(&input));
    assert_eq!(w3c_append(&mut fork, &input), 1);
    archive.push(1, input.clone()).unwrap();
    let one = w3c_set(&fork.header, &mut fork.tree, 59_500_000, 1);
    assert_eq!(w3c_append(&mut fork, &one), 2);
    archive.push(2, one.clone()).unwrap();
    archive.flush().unwrap();
    let f = fetch(&store, PREFIX).unwrap();
    let old = stored_bundles(&store, PREFIX, &f).unwrap();
    let old_bytes: Vec<_> = old
        .iter()
        .map(|b| (b.start, b.hash(), b.bytes().to_vec()))
        .collect();
    assert_eq!(archive.source_cursor(), 3);
    // A newer engine checkpoint is an input candidate, never a replacement for the original archive base.
    let newer = w3c_checkpoint(&_scratch, &mut fork);
    let mut archive = Archiver::open_based(&store, PREFIX, &newer).unwrap();
    assert_eq!(archive.source_cursor(), 3);
    assert!(
        archive.push(1, input).is_ok(),
        "an exact archived input is idempotent"
    );
    assert_eq!(
        archive.push(2, vec![0]).unwrap_err().name,
        "archive-source-mismatch"
    );
    let two = w3c_set(&fork.header, &mut fork.tree, 61_000_000, 2);
    assert_eq!(w3c_append(&mut fork, &two), 3);
    archive.push(3, two).unwrap();
    archive.flush().unwrap();
    let three = w3c_set(&fork.header, &mut fork.tree, 119_500_000, 3);
    assert_eq!(w3c_append(&mut fork, &three), 4);
    archive.push(4, three).unwrap();
    let four = w3c_set(&fork.header, &mut fork.tree, DAY + 1_000_000, 4);
    assert_eq!(w3c_append(&mut fork, &four), 5);
    archive.push(5, four).unwrap();
    archive.flush().unwrap();
    let fetched = fetch(&store, PREFIX).unwrap();
    assert_eq!(fetched.base.as_ref(), Some(&base));
    let mut restored = restore(&fetched).unwrap();
    assert_eq!(
        state_hash(&mut restored).unwrap(),
        state_hash(&mut fork.tree).unwrap()
    );
    let live = stored_bundles(&store, PREFIX, &fetched).unwrap();
    let rebuilt = rebuild_bundles(&fetched, Default::default()).unwrap();
    assert_eq!(
        live.iter().map(|b| b.hash()).collect::<Vec<_>>(),
        rebuilt.iter().map(|b| b.hash()).collect::<Vec<_>>()
    );
    for (start, hash, bytes) in old_bytes {
        let key = format!(
            "{PREFIX}bundles/{:08}/{:020}-{}",
            replica::history::day_of(start),
            start,
            to_hex(&hash)
        );
        assert_eq!(
            archive::bundle_body(&store.get(&key).unwrap().unwrap().bytes).unwrap(),
            bytes,
            "old cached bundle bytes survive extension"
        );
    }
    for (at, value) in [
        (59_500_000, 1),
        (61_000_000, 2),
        (119_500_000, 3),
        (DAY - 1, 3),
        (DAY + 1_000_000, 4),
    ] {
        let got = archive::seek(&store, PREFIX, &fork.header, at).unwrap();
        assert_eq!(
            got.state.nodes[&fork.header.zone].fields[&77],
            Value::Uint(value)
        );
        assert_eq!(
            public_snapshot(&got.state, &Redactions::default()),
            public_snapshot(
                &replica::history::seek::state_at(
                    rebuilt.iter().rev().find(|b| b.start <= at).unwrap(),
                    &fork.header,
                    at
                )
                .unwrap(),
                &Redactions::default()
            )
        );
    }
    assert_eq!(
        archive::seek(&store, PREFIX, &fork.header, 59_499_999)
            .err()
            .unwrap()
            .name,
        "history-none"
    );
    assert!(
        Archiver::open(
            &store,
            PREFIX,
            &fork.header,
            fork.header.zone,
            fork.header.kinds[0].clone()
        )
        .is_err()
    );
    // Rebuilding the public event/count indices from private archive bytes is exact too.
    for (key, bytes) in archive::rebuild_views(&fetched).unwrap() {
        assert_eq!(
            store.get(&format!("{PREFIX}{key}")).unwrap().unwrap().bytes,
            bytes
        );
    }
    let base_key = store
        .keys()
        .into_iter()
        .find(|k| k.contains("archive/base/"))
        .unwrap();
    let original = store.get(&base_key).unwrap().unwrap();
    store
        .put(&base_key, b"damaged", When::Is(&original.etag))
        .unwrap();
    assert_eq!(
        fetch(&store, PREFIX).err().unwrap().name,
        "archive-base-hash"
    );
    let changed = store.get(&base_key).unwrap().unwrap();
    store
        .put(&base_key, &original.bytes, When::Is(&changed.etag))
        .unwrap();
    assert_eq!(
        state_hash(&mut restore(&fetch(&store, PREFIX).unwrap()).unwrap()).unwrap(),
        state_hash(&mut fork.tree).unwrap()
    );
    let hashes: Vec<_> = store
        .keys()
        .iter()
        .filter(|k| {
            k.contains("archive/base/")
                || k.contains("archive/obj/")
                || k.contains("archive/range/")
        })
        .map(|k| (k.clone(), store.get(k).unwrap().unwrap().bytes))
        .collect();
    for (key, bytes) in hashes {
        assert!(store.put(&key, b"changed", When::Absent).is_err());
        assert_eq!(store.get(&key).unwrap().unwrap().bytes, bytes);
    }
    // #8923 moved this alone: observed bundles are format 3 with bucketed digests (with the old digest and
    // format the old sum comes back).
    assert_eq!(
        m20_store_sum_but_the_ten_cups(&store),
        "b8b802e59f6a721d00e2b5df48b2b94bcb097d256045e2a1ee6c51a9e03cf5bc",
        "M20: the bytes the whole-world bundler wrote"
    );
}

fn w3c_effect(
    header: &Header,
    tree: &mut replica::tree::Tree,
    at: i64,
    node: replica::ids::Id,
    audience: replica::world_model::Audience,
    body: replica::effects::Body,
) -> Vec<u8> {
    use replica::effects::{Actor, Body, Cause, Effect, Envelope, Part};
    use replica::encode::{Value, encode};
    let events = matches!(
        &body,
        Body::Transfer(replica::effects::TransferRec::Arrive { .. })
    )
    .then(|| {
        vec![replica::effects::Event {
            name: Name::new("archive:arrived").unwrap(),
            fields: Default::default(),
            changes: vec![],
            rest: Default::default(),
        }]
    });
    let e = Effect {
        envelope: Envelope {
            sequence: tree.next(),
            at,
            node,
            audience,
            cause: Cause::World,
            actor: Actor::World,
        },
        body,
        events,
        rest: Default::default(),
    };
    let bytes = encode(&Value::Map(
        [
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![e.to_value()])),
        ]
        .into(),
    ))
    .unwrap();
    tree.apply(header, &Part::read(&bytes).unwrap()).unwrap();
    bytes
}

fn w3c_fork_effect(
    fork: &mut sim::checkpoint::fork::Forked,
    at: i64,
    node: replica::ids::Id,
    audience: replica::world_model::Audience,
    body: replica::effects::Body,
) -> Vec<u8> {
    let raw = w3c_effect(&fork.header, &mut fork.tree, at, node, audience, body);
    w3c_append(fork, &raw);
    raw
}

#[test]
fn w3c_carried_public_state_return_settle_arrive_duplicate_and_private_frontier_seek() {
    use replica::effects::{Body, Change, ChangeRec, TransferRec};
    use replica::encode::Value;
    use replica::history::public_snapshot;
    use replica::ids::{Id, Scope};
    use replica::pose::{HandOff, Owner, Vec3};
    use replica::views::Redactions;
    use replica::world_model::{Audience, End};
    let (scratch, mut fork, _original) = w3c_fork("flights");
    let h = fork.header.clone();
    let private = Id::new(Scope([0x6a; 16]), 1).unwrap();
    let room = fork
        .tree
        .to_state()
        .nodes
        .iter()
        .find(|(id, n)| **id != h.zone && n.kind.as_str().starts_with("souls:room@"))
        .map(|(id, _)| *id)
        .unwrap();
    let kind = |plain: &str| {
        h.kinds
            .iter()
            .find(|k| k.as_str().starts_with(plain))
            .unwrap()
            .clone()
    };
    let container = fork.minter.mint().unwrap();
    let child = fork.minter.mint().unwrap();
    let slotted = fork.minter.mint().unwrap();
    let owned_link = fork.minter.mint().unwrap();
    let make = |node, kind, pose, audience, fields| ChangeRec {
        change: Change::Create {
            node,
            kind,
            pose,
            audience,
            fields,
        },
        rest: Default::default(),
    };
    w3c_fork_effect(
        &mut fork,
        60_000_000,
        room,
        Audience::Of(private),
        Body::Changes(vec![make(
            container,
            kind("souls:body@"),
            script::world::pose(room, None, 0),
            Audience::Of(private),
            [(99, Value::Bytes(b"private-container-marker".to_vec()))].into(),
        )]),
    );
    w3c_fork_effect(
        &mut fork,
        60_000_000,
        container,
        Audience::Everyone,
        Body::Changes(vec![
            make(
                child,
                kind("souls:cup@"),
                script::world::pose(container, None, 2),
                Audience::Everyone,
                Default::default(),
            ),
            make(
                slotted,
                kind("souls:cup@"),
                script::world::pose(container, Some(2), 0),
                Audience::Everyone,
                Default::default(),
            ),
        ]),
    );
    w3c_fork_effect(
        &mut fork,
        60_000_000,
        child,
        Audience::Everyone,
        Body::Changes(vec![
            ChangeRec {
                change: Change::Motion(HandOff {
                    node: child,
                    at: 60_000_000,
                    from: Owner::Mover,
                    to: Owner::Mover,
                    pose: script::world::pose(container, None, 2),
                    linear: Vec3::new(17, 0, 0),
                    angular: Vec3::ZERO,
                }),
                rest: Default::default(),
            },
            ChangeRec {
                change: Change::Link {
                    link: owned_link,
                    ty: Name::new("souls:seen-with").unwrap(),
                    ends: [child, slotted],
                    owner: End::First,
                    audience: Audience::Everyone,
                },
                rest: Default::default(),
            },
        ]),
    );
    let transfer = fork.minter.mint().unwrap();
    w3c_fork_effect(
        &mut fork,
        61_000_000,
        container,
        Audience::Of(private),
        Body::Transfer(TransferRec::Leave {
            transfer,
            node: container,
            lineage: h.lineage,
            zone: h.zone,
            pose: script::world::pose(room, None, 0),
        }),
    );
    let base = w3c_checkpoint(&scratch, &mut fork);
    assert_eq!(base.record, 5);
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    let mut truth = Vec::new();
    let ret = w3c_fork_effect(
        &mut fork,
        119_500_000,
        room,
        Audience::Of(private),
        Body::Transfer(TransferRec::Return {
            transfer,
            reason: Name::new("souls:returned").unwrap(),
        }),
    );
    a.push(5, ret).unwrap();
    truth.push((119_500_000, fork.tree.to_state()));
    a.flush().unwrap();
    let public_before = stored_bundles(&store, PREFIX, &fetch(&store, PREFIX).unwrap()).unwrap();
    let private_only = w3c_fork_effect(
        &mut fork,
        119_600_000,
        container,
        Audience::Of(private),
        Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: container,
                field: 99,
                to: Value::Bytes(b"private-only-change".to_vec()),
                by: None,
            },
            rest: Default::default(),
        }]),
    );
    a.push(6, private_only).unwrap();
    a.flush().unwrap();
    assert_eq!(
        stored_bundles(&store, PREFIX, &fetch(&store, PREFIX).unwrap()).unwrap(),
        public_before,
        "private-only change causes no new public bytes or timing observation"
    );
    let motion = |at, x| {
        Body::Changes(vec![ChangeRec {
            change: Change::Motion(HandOff {
                node: child,
                at,
                from: Owner::Mover,
                to: Owner::Mover,
                pose: script::world::pose(container, None, x),
                linear: Vec3::new(17, 0, 0),
                angular: Vec3::ZERO,
            }),
            rest: Default::default(),
        }])
    };
    let sample = w3c_fork_effect(
        &mut fork,
        120_000_000,
        child,
        Audience::Everyone,
        motion(120_000_000, 3),
    );
    a.push(7, sample).unwrap();
    let sampled_state = fork.tree.to_state();
    truth.push((120_000_000, sampled_state.clone()));
    let thinned = w3c_fork_effect(
        &mut fork,
        120_100_000,
        child,
        Audience::Everyone,
        motion(120_100_000, 4),
    );
    a.push(8, thinned).unwrap();
    a.flush().unwrap();
    assert_eq!(
        archive::seek(&store, PREFIX, &h, 120_100_000)
            .unwrap()
            .state
            .nodes[&child]
            .motion,
        sampled_state.nodes[&child].motion,
        "the existing Sampled rule retains the genuine earlier sample"
    );
    let sample = w3c_fork_effect(
        &mut fork,
        121_100_000,
        child,
        Audience::Everyone,
        motion(121_100_000, 5),
    );
    a.push(9, sample).unwrap();
    truth.push((121_100_000, fork.tree.to_state()));
    let flown = fork.minter.mint().unwrap();
    let leave = w3c_fork_effect(
        &mut fork,
        179_500_000,
        child,
        Audience::Everyone,
        Body::Transfer(TransferRec::Leave {
            transfer: flown,
            node: child,
            lineage: h.lineage,
            zone: h.zone,
            pose: script::world::pose(room, None, 4),
        }),
    );
    a.push(10, leave).unwrap();
    truth.push((179_500_000, fork.tree.to_state()));
    a.flush().unwrap();
    drop(a);
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    let arrive = w3c_fork_effect(
        &mut fork,
        239_500_000,
        room,
        Audience::Everyone,
        Body::Transfer(TransferRec::Arrive {
            transfer: flown,
            carried: vec![],
        }),
    );
    a.push(11, arrive).unwrap();
    truth.push((239_500_000, fork.tree.to_state()));
    let duplicate = w3c_fork_effect(
        &mut fork,
        239_600_000,
        room,
        Audience::Everyone,
        Body::Transfer(TransferRec::Arrive {
            transfer: flown,
            carried: vec![],
        }),
    );
    a.push(12, duplicate).unwrap();
    truth.push((239_600_000, fork.tree.to_state()));
    let settled = fork.minter.mint().unwrap();
    let leave = w3c_fork_effect(
        &mut fork,
        299_500_000,
        child,
        Audience::Everyone,
        Body::Transfer(TransferRec::Leave {
            transfer: settled,
            node: child,
            lineage: h.lineage,
            zone: h.zone,
            pose: script::world::pose(room, None, 8),
        }),
    );
    a.push(13, leave).unwrap();
    let settle = w3c_fork_effect(
        &mut fork,
        359_500_000,
        room,
        Audience::Everyone,
        Body::Transfer(TransferRec::Settle { transfer: settled }),
    );
    a.push(14, settle).unwrap();
    truth.push((359_500_000, fork.tree.to_state()));
    a.flush().unwrap();
    let f = fetch(&store, PREFIX).unwrap();
    assert_eq!(
        state_hash(&mut restore(&f).unwrap()).unwrap(),
        state_hash(&mut fork.tree).unwrap()
    );
    let bundles = stored_bundles(&store, PREFIX, &f).unwrap();
    assert_eq!(bundles, rebuild_bundles(&f, Default::default()).unwrap());
    // #8939 and #8923 moved this: the reopen removes the bundles the last run left that its remake did not write
    // again, and observed bundles are format 3 with bucketed digests.
    assert_eq!(
        m20_store_sum(&store),
        "6460b8d013f78399e7a67d57a6f9ade8ed44964803f181221923f8e51282619d",
        "M20: the bytes the whole-world bundler wrote"
    );
    for (at, state) in truth {
        let got = archive::seek(&store, PREFIX, &h, at).unwrap();
        // Existing public history displays live nodes; carry/opaque context remains in its reader between rows.
        let projected = replica::stream::public::project(&h, &state).unwrap();
        let expected = replica::history::seek::live_observation(&h, &projected).unwrap();
        assert_eq!(
            public_snapshot(&got.state, &Redactions::default()),
            public_snapshot(&expected, &Redactions::default()),
            "canonical visible state at{at}"
        );
        if at == 119_500_000 {
            assert_eq!(got.state.nodes[&slotted].slot, Some(2));
            assert_eq!(got.state.nodes[&child].motion, state.nodes[&child].motion);
            assert_eq!(got.state.nodes[&child].parent, Some(container));
            assert_eq!(got.state.links[&owned_link], state.links[&owned_link]);
        }
    }
    assert!(bundles.iter().any(|b| {if let Value::Map(view)=&b.view && let Some(Value::Array(records))=view.get(&8) {records.iter().filter_map(|v|w3c_view_effect(&h,v)).filter(|e|matches!(&e.body,Body::Changes(changes) if changes.iter().any(|c|matches!(&c.change,Change::Motion(_))))).count()>=2} else {false}}),"genuine public future motion samples reach the matching WASM corpus");
    let mut arrivals = 0;
    for (key, bytes) in archive::rebuild_views(&f).unwrap() {
        assert_eq!(
            store.get(&format!("{PREFIX}{key}")).unwrap().unwrap().bytes,
            bytes
        );
        if key.starts_with("history/everyone/events/") {
            arrivals += replica::history::events::EventIndex::read(&bytes)
                .unwrap()
                .rows
                .iter()
                .filter(|r| r.kind.as_str() == "archive:arrived")
                .count();
        }
    }
    assert_eq!(
        arrivals, 2,
        "both genuine arrival events, including the idempotent duplicate, remain visible"
    );
    for b in bundles {
        for word in [
            b"private-container-marker".as_slice(),
            b"private-only-change".as_slice(),
        ] {
            assert!(!b.bytes().windows(word.len()).any(|x| x == word));
        }
        let value = decode(b.bytes()).unwrap().value;
        assert!(
            !contains_value(&value, &private.to_value()),
            "private audience principal is absent"
        );
        assert!(
            !contains_value(&value, &transfer.to_value()),
            "private flight identity is absent"
        );
        if let Value::Map(mut observation) = b.observation.clone().unwrap() {
            let original = Value::Map(observation.clone());
            let Value::Array(rows) = observation.get_mut(&5).unwrap() else {
                panic!("rows");
            };
            if !rows.is_empty() {
                rows.remove(0);
                let missing = Bundle::new_based(
                    b.header.clone(),
                    b.start,
                    b.length,
                    b.snapshot.clone(),
                    b.view.clone(),
                    Value::Map(observation),
                )
                .unwrap();
                assert!(
                    replica::history::seek::state_at(&missing, &h, b.start + b.length - 1).is_err(),
                    "missing context row refused"
                );
                let Value::Map(mut wrong) = original else {
                    unreachable!()
                };
                let Value::Array(rows) = wrong.get_mut(&5).unwrap() else {
                    unreachable!()
                };
                let Value::Array(row) = &mut rows[0] else {
                    unreachable!()
                };
                row[4] = Value::Bytes(vec![0; 32]);
                let wrong = Bundle::new_based(
                    b.header.clone(),
                    b.start,
                    b.length,
                    b.snapshot.clone(),
                    b.view.clone(),
                    Value::Map(wrong),
                )
                .unwrap();
                assert!(
                    replica::history::seek::state_at(&wrong, &h, b.start + b.length - 1).is_err(),
                    "wrong prior digest refused"
                );
            }
        }
        assert!(words(&value, b.bytes(), &["private-container-marker"]).is_empty());
        // Bind the exact native seek corpus for the matching WASM-only caller check when explicitly requested.
        w3c_vectors(&h, &b);
    }
}

/// #8861: a fork's bundles and their observations without what is in a closed container: there as the fork began, put
/// in and taken out, each landing in a record of its own.
#[test]
fn i8861_a_forks_bundles_tell_nothing_of_what_is_in_a_closed_container() {
    use replica::effects::{Body, Change, ChangeRec, State, TransferRec};
    use replica::history::events::ClosedKinds;
    use replica::history::public_snapshot;
    use replica::ids::Id;
    use replica::views::Redactions;
    use replica::world_model::Audience;
    let closed: ClosedKinds = std::sync::Arc::new(["souls:room".to_owned()].into());
    let (_scratch, mut fork, base) = w3c_fork("closed");
    let h = fork.header.clone();
    let room = *fork
        .tree
        .to_state()
        .nodes
        .iter()
        .find(|(_, n)| n.kind.as_str().starts_with("souls:room@"))
        .expect("a room")
        .0;
    let inside = |s: &State, n: Id| {
        let up = |n: &Id| s.nodes[n].parent;
        std::iter::successors(up(&n), up).any(|p| p == room)
    };
    let mut raws = vec![fork.head.clone()];
    let mut truth = Vec::new();
    let cup = |node, parent| {
        let kind = h
            .kinds
            .iter()
            .find(|k| k.as_str().starts_with("souls:cup@"));
        let change = Change::Create {
            node,
            kind: kind.expect("a cup").clone(),
            pose: script::world::pose(parent, None, 0),
            audience: Audience::Everyone,
            fields: Default::default(),
        };
        Body::Changes(vec![ChangeRec {
            change,
            rest: Default::default(),
        }])
    };
    let everyone = Audience::Everyone;
    let (ring, bag, coin) = (
        fork.minter.mint().unwrap(),
        fork.minter.mint().unwrap(),
        fork.minter.mint().unwrap(),
    );
    for (at, node, parent) in [(60, ring, room), (61, bag, h.zone), (62, coin, bag)] {
        let body = cup(node, parent);
        raws.push(w3c_fork_effect(
            &mut fork,
            at * 1_000_000,
            parent,
            everyone,
            body,
        ));
        truth.push((at * 1_000_000, fork.tree.to_state()));
    }
    for (at, to) in [(63, room), (150, h.zone), (152, room), (240, h.zone)] {
        let transfer = fork.minter.mint().unwrap();
        let leave = TransferRec::Leave {
            transfer,
            node: bag,
            lineage: h.lineage,
            zone: h.zone,
            pose: script::world::pose(to, None, at),
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: vec![],
        };
        for (at, node, body) in [(at, bag, leave), (at + 1, to, arrive)] {
            let body = Body::Transfer(body);
            raws.push(w3c_fork_effect(
                &mut fork,
                at * 1_000_000,
                node,
                everyone,
                body,
            ));
        }
        truth.push(((at + 1) * 1_000_000, fork.tree.to_state()));
    }
    let store = Memory::default();
    let open = |store| {
        Archiver::open_based_with_redactions(
            store,
            PREFIX,
            &base,
            Redactions::default(),
            closed.clone(),
        )
        .unwrap()
    };
    let mut a = open(&store);
    let half = raws.len() / 2;
    for (n, raw) in raws.iter().enumerate() {
        if n == half {
            // A restart derives them again from the base.
            a.flush().unwrap();
            drop(a);
            a = open(&store);
        }
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    let f = fetch(&store, PREFIX).unwrap();
    let stored = stored_bundles(&store, PREFIX, &f).unwrap();
    let again = archive::rebuild_bundles_with_redactions(&f, Redactions::default(), closed.clone());
    assert_eq!(stored, again.unwrap());
    for (at, world) in truth {
        let mut open = world.clone();
        open.nodes.retain(|n, _| !inside(&world, *n));
        let shut = |n: &Id| world.nodes.contains_key(n) && inside(&world, *n);
        open.links.retain(|_, l| !l.ends.iter().any(shut));
        let projected = replica::stream::public::project(&h, &open).unwrap();
        let expected = replica::history::seek::live_observation(&h, &projected).unwrap();
        let got = archive::seek(&store, PREFIX, &h, at).unwrap().state;
        assert_eq!(
            public_snapshot(&got, &Redactions::default()),
            public_snapshot(&expected, &Redactions::default()),
            "the world at {at}"
        );
    }
    let names = |id: Id| {
        let id = replica::encode::encode(&id.to_value()).unwrap();
        stored
            .iter()
            .filter(|b| b.bytes().windows(id.len()).any(|w| w == id))
            .count()
    };
    assert_eq!(names(ring), 0, "what was never taken out is in no bundle");
    assert!(names(coin) > 0, "what was is");
}

/// #8939: a fork archived by an older rule, opened again with a closed kind: the remake writes its windows again, and
/// no old bundle, nor a day index row of one, is left that tells what went inside.
#[test]
fn i8939_a_forks_remake_keeps_no_old_bundle_of_what_went_inside() {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::history::DayIndex;
    use replica::history::events::ClosedKinds;
    use replica::views::Redactions;
    use replica::world_model::Audience;
    let closed: ClosedKinds = std::sync::Arc::new(["souls:room".to_owned()].into());
    let (_scratch, mut fork, base) = w3c_fork("stale");
    let h = fork.header.clone();
    let room = *fork
        .tree
        .to_state()
        .nodes
        .iter()
        .find(|(_, n)| n.kind.as_str().starts_with("souls:room@"))
        .expect("a room")
        .0;
    let cup_kind = h
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:cup@"))
        .expect("a cup")
        .clone();
    let cup = |node, parent| {
        let change = Change::Create {
            node,
            kind: cup_kind.clone(),
            pose: script::world::pose(parent, None, 0),
            audience: Audience::Everyone,
            fields: Default::default(),
        };
        Body::Changes(vec![ChangeRec {
            change,
            rest: Default::default(),
        }])
    };
    let (ring, coin, mug) = (
        fork.minter.mint().unwrap(),
        fork.minter.mint().unwrap(),
        fork.minter.mint().unwrap(),
    );
    // A ring and, two minutes on, a coin made in the room, each the only change of its window; then a mug outside.
    let mut raws = vec![fork.head.clone()];
    for (at, node, parent) in [(60, ring, room), (180, coin, room), (300, mug, h.zone)] {
        let body = cup(node, parent);
        raws.push(w3c_fork_effect(
            &mut fork,
            at * 1_000_000,
            parent,
            Audience::Everyone,
            body,
        ));
    }
    let store = Memory::default();
    let run = |closed: ClosedKinds| {
        let mut a = Archiver::open_based_with_redactions(
            &store,
            PREFIX,
            &base,
            Redactions::default(),
            closed,
        )
        .unwrap();
        if a.source_cursor() == 0 {
            for (n, raw) in raws.iter().enumerate() {
                a.push(n as u64, raw.clone()).unwrap();
            }
        }
        a.flush().unwrap();
    };
    let objects = || -> Vec<(String, Vec<u8>)> {
        let keys = store.list(&format!("{PREFIX}bundles/")).unwrap();
        keys.into_iter()
            .filter(|k| !k.ends_with("/index"))
            .map(|k| {
                let stored = store.get(&k).unwrap().unwrap().bytes;
                (k, archive::bundle_body(&stored).unwrap())
            })
            .collect()
    };
    let named = || -> Vec<String> {
        let keys = store.list(&format!("{PREFIX}bundles/")).unwrap();
        keys.into_iter()
            .filter(|k| k.ends_with("/index"))
            .flat_map(|k| {
                let ix = DayIndex::read(&store.get(&k).unwrap().unwrap().bytes).unwrap();
                ix.bundles.into_iter().map(|(_, key, _)| key)
            })
            .collect()
    };
    let telling = |id: replica::ids::Id| {
        let id = replica::encode::encode(&id.to_value()).unwrap();
        objects()
            .into_iter()
            .filter(|(_, b)| b.windows(id.len()).any(|w| w == id))
            .map(|(k, _)| k)
            .collect::<Vec<_>>()
    };
    run(ClosedKinds::default());
    let told = telling(ring);
    assert!(
        !told.is_empty() && !telling(coin).is_empty(),
        "the old rule told both"
    );
    assert!(told.iter().all(|k| named().contains(k)), "and named them");

    run(closed.clone());
    assert_eq!(
        telling(ring),
        Vec::<String>::new(),
        "no bundle tells the ring"
    );
    assert_eq!(telling(coin), Vec::<String>::new(), "nor the coin");
    let mut there: Vec<String> = objects().into_iter().map(|(k, _)| k).collect();
    let mut rows = named();
    there.sort();
    rows.sort();
    assert_eq!(
        rows, there,
        "each row names a bundle there, and each bundle there is named"
    );
    assert!(!telling(mug).is_empty(), "the mug outside is told");
    let f = fetch(&store, PREFIX).unwrap();
    let stored = stored_bundles(&store, PREFIX, &f).unwrap();
    let again = archive::rebuild_bundles_with_redactions(&f, Redactions::default(), closed);
    assert_eq!(stored, again.unwrap());
}

/// #8939 (review): a fork stopped without its last object closed, as a served stop or a crash leaves it, keeps every
/// window past its last closed object through its next open, until the log's tail fed again passes it; then the
/// history is whole and no bundle is left that no index names.
#[test]
fn i8939_a_forks_open_keeps_the_windows_its_closed_objects_do_not_reach() {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::history::DayIndex;
    use replica::views::Redactions;
    use replica::world_model::Audience;
    let (_scratch, mut fork, base) = w3c_fork("tail");
    let h = fork.header.clone();
    let cup_kind = h
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:cup@"))
        .expect("a cup")
        .clone();
    let mut raws = vec![fork.head.clone()];
    // A cup made in the open each minute: a window each.
    for minute in 1..=8 {
        let node = fork.minter.mint().unwrap();
        let change = Change::Create {
            node,
            kind: cup_kind.clone(),
            pose: script::world::pose(h.zone, None, 0),
            audience: Audience::Everyone,
            fields: Default::default(),
        };
        let body = Body::Changes(vec![ChangeRec {
            change,
            rest: Default::default(),
        }]);
        raws.push(w3c_fork_effect(
            &mut fork,
            minute * 60_000_000,
            h.zone,
            Audience::Everyone,
            body,
        ));
    }
    let store = Memory::default();
    let open = || {
        Archiver::open_based_with_redactions(
            &store,
            PREFIX,
            &base,
            Redactions::default(),
            Default::default(),
        )
        .unwrap()
    };
    let named = || -> Vec<String> {
        let mut keys: Vec<String> = (store
            .list(&format!("{PREFIX}bundles/"))
            .unwrap()
            .into_iter())
        .filter(|k| k.ends_with("/index"))
        .flat_map(|k| {
            let ix = DayIndex::read(&store.get(&k).unwrap().unwrap().bytes).unwrap();
            ix.bundles.into_iter().map(|(_, key, _)| key)
        })
        .collect();
        keys.sort();
        keys
    };
    let objects = || -> Vec<String> {
        (store
            .list(&format!("{PREFIX}bundles/"))
            .unwrap()
            .into_iter())
        .filter(|k| !k.ends_with("/index"))
        .collect()
    };
    let mut a = open();
    // The first four records each close an object; the rest stay in the open one.
    a.packer.set_target(1);
    for (n, raw) in raws.iter().enumerate().take(4) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.packer.set_target(1 << 30);
    for (n, raw) in raws.iter().enumerate().skip(4) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    // Published as a running world does, then stopped with its open object not closed.
    a.publish_open().unwrap();
    a.shelf.flush().unwrap();
    drop(a);
    let before = named();
    assert!(before.len() >= 8, "a window a minute: {before:?}");

    let mut a = open();
    let resumed = a.durable_cursor();
    assert!(
        resumed < raws.len() as u64 - 3,
        "the tail is not in a closed object"
    );
    let after = named();
    let there = objects();
    for key in &before {
        assert!(after.contains(key), "{key} is still named after the open");
        assert!(there.contains(key), "{key} is still there after the open");
    }
    // The tail fed again, then closed: every window named, and no bundle that none names.
    for (n, raw) in raws.iter().enumerate().skip(resumed as usize) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    let mut there = objects();
    there.sort();
    assert_eq!(named(), there);
    let f = fetch(&store, PREFIX).unwrap();
    let stored = stored_bundles(&store, PREFIX, &f).unwrap();
    assert_eq!(stored, rebuild_bundles(&f, Default::default()).unwrap());
}

fn contains_value(value: &replica::encode::Value, needle: &replica::encode::Value) -> bool {
    use replica::encode::Value;
    value == needle
        || match value {
            Value::Map(m) => m.values().any(|v| contains_value(v, needle)),
            Value::Array(a) => a.iter().any(|v| contains_value(v, needle)),
            _ => false,
        }
}

#[test]
fn w3c_existing_text_store_redactions_refresh_publication_and_store_only_rebuild() {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::encode::Value;
    use replica::ids::{Minter, Scope};
    use replica::world_model::Audience;
    let (scratch, mut fork, base) = w3c_fork("redactions");
    let text =
        sim::text::Store::open_dir(&scratch.join("words"), Minter::new(Scope([0x73; 16]))).unwrap();
    let reference = text
        .write(
            b"removed-reference-words",
            Audience::Everyone,
            fork.header.zone,
        )
        .unwrap();
    let reference_value = Value::Map([(replica::audience::REFERENCE, reference.to_value())].into());
    let raw = w3c_change(
        &fork.header,
        &mut fork.tree,
        60_000_000,
        Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: fork.header.zone,
                field: 88,
                to: reference_value.clone(),
                by: None,
            },
            rest: Default::default(),
        }]),
    );
    assert_eq!(w3c_append(&mut fork, &raw), 1);
    let store = Memory::default();
    let mut a = Archiver::open_based_with_redactions(
        &store,
        PREFIX,
        &base,
        text.redactions(),
        Default::default(),
    )
    .unwrap();
    a.push(0, fork.head.clone()).unwrap();
    a.push(1, raw).unwrap();
    a.flush().unwrap();
    let fetched = fetch(&store, PREFIX).unwrap();
    let old = stored_bundles(&store, PREFIX, &fetched).unwrap();
    let state = archive::seek(&store, PREFIX, &fork.header, 60_000_000)
        .unwrap()
        .state;
    assert_eq!(state.nodes[&fork.header.zone].fields[&88], reference_value);
    text.remove(
        reference,
        fork.header.zone,
        60_000_001,
        sim::text::Grade::Erased,
    )
    .unwrap();
    assert!(a.refresh_redactions(text.redactions()).unwrap());
    assert!(!a.refresh_redactions(text.redactions()).unwrap());
    let fresh = stored_bundles(&store, PREFIX, &fetched).unwrap();
    assert_ne!(
        fresh.iter().map(|b| b.hash()).collect::<Vec<_>>(),
        old.iter().map(|b| b.hash()).collect::<Vec<_>>()
    );
    let redacted = archive::seek(&store, PREFIX, &fork.header, 60_000_000)
        .unwrap()
        .state;
    assert_eq!(
        redacted.nodes[&fork.header.zone].fields[&88],
        text.redactions().scrub(reference_value)
    );
    assert_eq!(
        fresh,
        archive::rebuild_bundles_with_redactions(&fetched, text.redactions(), Default::default())
            .unwrap()
    );
    for bundle in &fresh {
        w3c_vectors(&fork.header, bundle);
    }
    for (key, bytes) in
        archive::rebuild_views_with_redactions(&fetched, text.redactions(), Default::default())
            .unwrap()
    {
        assert_eq!(
            store.get(&format!("{PREFIX}{key}")).unwrap().unwrap().bytes,
            bytes
        );
    }
    let mut reopened = Archiver::open_based_with_redactions(
        &store,
        PREFIX,
        &base,
        text.redactions(),
        Default::default(),
    )
    .unwrap();
    // #8939: closed, the reopened archive drops the bundle the refresh replaced in the window it ends in.
    reopened.flush().unwrap();
    drop(reopened);
    assert_eq!(stored_bundles(&store, PREFIX, &fetched).unwrap(), fresh);
    // #8939 and #8923 moved this: the closed reopen removes the bundle the refresh replaced, which no index names,
    // and observed bundles are format 3 with bucketed digests.
    assert_eq!(
        m20_store_sum_but_the_ten_cups(&store),
        "9f8bf05f3e14c7c4ea0584f8b9ce7d37b479ef99582d83f08aa9780beb272226",
        "M20: the bytes the whole-world bundler wrote"
    );
    // #8939: the old bundles gone are exactly those no index names now; one still there has its bytes.
    let named: Vec<String> = store
        .keys()
        .into_iter()
        .filter(|k| k.contains("bundles/") && k.ends_with("/index"))
        .flat_map(|k| {
            let ix = replica::history::DayIndex::read(&store.get(&k).unwrap().unwrap().bytes);
            ix.unwrap().bundles.into_iter().map(|(_, key, _)| key)
        })
        .collect();
    for bundle in old {
        let key = format!(
            "{PREFIX}bundles/{:08}/{:020}-{}",
            replica::history::day_of(bundle.start),
            bundle.start,
            to_hex(&bundle.hash())
        );
        let object = store.get(&key).unwrap();
        assert_eq!(
            object.is_some(),
            named.contains(&key),
            "{key}: there if and only if named"
        );
        if let Some(object) = object {
            assert_eq!(
                archive::bundle_body(&object.bytes).unwrap(),
                bundle.bytes(),
                "erasure never rewrites already immutable bytes"
            );
        }
    }
    assert_eq!(
        state_hash(&mut restore(&fetched).unwrap()).unwrap(),
        state_hash(&mut fork.tree).unwrap(),
        "redaction changes views only"
    );
    for key in store
        .keys()
        .into_iter()
        .filter(|k| k.contains("bundles/") && !k.ends_with("/index"))
    {
        let body = archive::bundle_body(&store.get(&key).unwrap().unwrap().bytes).unwrap();
        assert!(
            words(
                &decode(&body).unwrap().value,
                &body,
                &["removed-reference-words"]
            )
            .is_empty()
        );
    }
}

/// The same native-result corpus feeds the real WASM export for carried and redacted history.
fn w3c_vectors(h: &Header, b: &Bundle) {
    use replica::effects::{Body, Change};
    use replica::encode::Value;
    if let Ok(path) = std::env::var("W3C_HISTORY_VECTORS") {
        let path = std::path::Path::new(&path);
        std::fs::create_dir_all(path).unwrap();

        let stem = format!("{}-{}", b.start, to_hex(&b.hash()));
        std::fs::write(path.join(format!("{stem}.header")), h.stored()).unwrap();
        std::fs::write(path.join(format!("{stem}.bundle")), b.bytes()).unwrap();
        for at in [b.start, b.start + b.length - 1] {
            let state = replica::history::seek::state_at(b, h, at).unwrap();
            let nodes = state
                .nodes
                .iter()
                .map(|(id, n)| {
                    let mut row = std::collections::BTreeMap::from([
                        (1, id.to_value()),
                        (2, Value::Text(n.kind.clone())),
                        (6, Value::Map((*n.fields).clone())),
                    ]);
                    row.extend(n.parent.map(|p| (3, p.to_value())));
                    row.extend(n.slot.map(|s| (4, Value::Uint(s))));
                    row.extend(n.place.clone().map(|p| (7, p)));
                    row.extend(n.motion.clone().map(|m| (8, m)));
                    Value::Map(row)
                })
                .collect();
            let int = |n: i64| {
                if n >= 0 {
                    Value::Uint(n as u64)
                } else {
                    Value::Nint(n.unsigned_abs() - 1)
                }
            };
            let mut samples = Vec::new();
            if let Value::Map(view) = &b.view
                && let Some(Value::Array(records)) = view.get(&8)
            {
                for effect in records.iter().filter_map(|v| w3c_view_effect(h, v)) {
                    if let Body::Changes(changes) = effect.body {
                        for change in changes {
                            if let Change::Motion(motion) = change.change
                                && motion.at > at
                            {
                                let mut row = std::collections::BTreeMap::from([
                                    (1, motion.node.to_value()),
                                    (2, motion.pose.frame.node.to_value()),
                                    (4, int(motion.at)),
                                    (
                                        5,
                                        Value::Array(vec![
                                            int(motion.pose.position.x),
                                            int(motion.pose.position.y),
                                            int(motion.pose.position.z),
                                        ]),
                                    ),
                                ]);
                                row.extend(motion.pose.frame.slot.map(|s| (3, Value::Uint(s))));
                                samples.push(Value::Map(row));
                            }
                        }
                    }
                }
            }
            let expected = Value::Map(
                [
                    (1, Value::Bytes(state.hash().unwrap().to_bytes())),
                    (2, Value::Array(nodes)),
                    (3, Value::Array(samples)),
                    (4, int(b.start)),
                    (5, int(b.length)),
                ]
                .into(),
            );
            std::fs::write(
                path.join(format!("{stem}.{at}.expected")),
                replica::encode::encode(&expected).unwrap(),
            )
            .unwrap();
        }
    }
}

/// Decode the unchanged genuine view entry through the public canonical Part reader. Only the existing,
/// validated carried marker is a non-effect record; malformed effect records must fail this fixture.
fn w3c_view_effect(
    header: &Header,
    value: &replica::encode::Value,
) -> Option<replica::effects::Effect> {
    use replica::encode::{Value, encode};
    if let Value::Map(map) = value
        && map.contains_key(&0)
    {
        assert_eq!(map.len(), 1, "a carried marker is not an effect");
        assert!(
            replica::views::Carried::read(value)
                .expect("canonical carried record")
                .is_some()
        );
        return None;
    }
    let bytes = encode(&Value::Map(
        [
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![value.clone()])),
        ]
        .into(),
    ))
    .unwrap();
    let mut entries = replica::effects::Part::read(&bytes)
        .expect("canonical genuine view effect")
        .effects;
    assert_eq!(entries.len(), 1);
    entries.pop()
}

#[test]
fn w3655_legacy_empty_parts_preserve_day_source_and_reopen() {
    use archive::Packer;
    use replica::effects::Part;
    let store = Memory::default();
    let queued = Rc::new(RefCell::new(Vec::new()));
    let log = queued.clone();
    let mut world = script::world(
        1,
        0,
        Some(Box::new(move |b| log.borrow_mut().push(b.to_vec()))),
    );
    let boot = queued.borrow().len();
    script::tick(&mut world, 86_400 * 20 + 1, 1, 0);
    let before_empty = world.tree.to_state();
    let empty = script::tick(&mut world, 86_400 * 20 + 2, 0, 0);
    assert!(Part::read(&empty).unwrap().effects.is_empty());
    assert_eq!(
        world.tree.to_state(),
        before_empty,
        "empty parts invent no time or state"
    );
    script::tick(&mut world, 86_400 * 20 + 3, 0, 0);
    script::tick(&mut world, 2 * 86_400 * 20 + 1, 1, 0);
    script::tick(&mut world, 2 * 86_400 * 20 + 2, 0, 0);
    let records = queued.borrow().clone();
    assert_eq!(records.len(), boot + 5);
    let node = world.tree.node(world.tree.root()).unwrap();
    let (root, kind) = (node.id(), node.kind().clone());
    {
        let mut packer =
            Packer::open(&store, PREFIX, world.header.stored(), root, kind.clone()).unwrap();
        packer.set_target(1);
        for (n, raw) in records[..boot + 2].iter().enumerate() {
            packer.push(n as u64, raw.clone()).unwrap();
        }
        packer.flush().unwrap();
        assert_eq!(
            fetch(&store, PREFIX)
                .unwrap()
                .manifests
                .iter()
                .map(|m| m.day)
                .collect::<Vec<_>>(),
            [0, 1]
        );
    }
    let mut packer = Packer::open(&store, PREFIX, world.header.stored(), root, kind).unwrap();
    packer.set_target(1);
    for (n, raw) in records.iter().enumerate().skip(boot + 2) {
        packer.push(n as u64, raw.clone()).unwrap();
    }
    packer.flush().unwrap();
    let fetched = fetch(&store, PREFIX).unwrap();
    assert_eq!(
        fetched.manifests.iter().map(|m| m.day).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(
        fetched
            .manifests
            .iter()
            .map(|m| m.rows.iter().map(|r| r.count).sum::<u64>())
            .sum::<u64>(),
        records.len() as u64
    );
    let mut next = 0;
    let mut stored = Vec::new();
    for segment in &fetched.segments {
        assert_eq!(
            segment.first, next,
            "every accepted physical record is contiguous"
        );
        assert_eq!(segment.header, world.header.stored());
        next += segment.records.len() as u64;
        stored.extend(segment.records.clone());
    }
    assert_eq!(
        stored, records,
        "fetch validates original object checksums and exact source bytes"
    );
    assert_eq!(
        state_hash(&mut restore(&fetched).unwrap()).unwrap(),
        state_hash(&mut world.tree).unwrap()
    );
}

#[test]
fn w3655_legacy_empty_initial_part_keeps_named_refusals_and_store_unchanged() {
    use archive::Packer;
    use replica::effects::Part;
    let store = Memory::default();
    let mut world = script::world(0, 0, None);
    let empty = script::tick(&mut world, 0, 0, 0);
    assert!(Part::read(&empty).unwrap().effects.is_empty());
    let node = world.tree.node(world.tree.root()).unwrap();
    let (root, kind) = (node.id(), node.kind().clone());
    let mut packer = Packer::open(&store, PREFIX, world.header.stored(), root, kind).unwrap();
    packer.set_target(1);
    assert_eq!(
        packer.push(1, empty.clone()).unwrap_err().name,
        "archive-gap"
    );
    assert!(store.keys().is_empty());
    let malformed = vec![0xff];
    let expected = Part::read(&malformed).unwrap_err().name;
    assert_eq!(packer.push(0, malformed).unwrap_err().name, expected);
    assert!(store.keys().is_empty());
    packer.push(0, empty.clone()).unwrap();
    packer.flush().unwrap();
    let fetched = fetch(&store, PREFIX).unwrap();
    assert_eq!(fetched.manifests.len(), 1);
    assert_eq!(
        fetched.manifests[0].day, 0,
        "untimed initial metadata bucket is unchanged"
    );
    assert_eq!(fetched.segments[0].records, [empty]);
    let before = store
        .keys()
        .iter()
        .map(|k| (k.clone(), store.get(k).unwrap().unwrap().bytes))
        .collect::<Vec<_>>();
    assert_eq!(packer.push(2, vec![0xff]).unwrap_err().name, "archive-gap");
    assert_eq!(
        store
            .keys()
            .iter()
            .map(|k| (k.clone(), store.get(k).unwrap().unwrap().bytes))
            .collect::<Vec<_>>(),
        before
    );
}

/// B15 (#2750): a fresh world that goes idle mid-window still publishes that window. It is written under its content
/// hash, published again without a conflict, and replaced in the day index (one row per start) when it closes.
#[test]
fn b15_an_idle_fresh_world_publishes_its_open_window() {
    use replica::history::DayIndex;
    let store = Memory::default();
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        3,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let mut a = Archiver::open(&store, PREFIX, &w.header, root, kind).expect("opens");
    let mut n = 0u64;
    let mut run =
        |w: &mut script::World, a: &mut Archiver<&Memory>, seconds: std::ops::Range<u64>| {
            for t in seconds {
                script::tick(w, t * 20, 5, 7 * 20);
            }
            for p in queue.borrow_mut().drain(..) {
                a.push(n, p).expect("archives");
                n += 1;
            }
        };
    let index = |store: &Memory| {
        let o = store
            .get(&format!("{PREFIX}bundles/00000000/index"))
            .expect("get")
            .expect("the open day's index is published");
        DayIndex::read(&o.bytes).expect("index").bundles
    };
    run(&mut w, &mut a, 0..20);
    a.publish_open().expect("publishes the open window");
    let first = index(&store);
    assert_eq!(first.len(), 1, "one row for the open window");
    assert!(
        first[0].1.contains('-'),
        "an open window's key carries its hash"
    );
    assert!(
        store.get(&first[0].1).expect("get").is_some(),
        "its bundle is stored"
    );
    a.publish_open().expect("the same window again, unchanged");
    run(&mut w, &mut a, 20..40);
    a.publish_open().expect("the window, grown");
    let grown = index(&store);
    assert_eq!(grown.len(), 1, "still one row for the start");
    assert_ne!(grown[0].1, first[0].1, "the grown window has a new key");
    a.flush()
        .expect("closing the window does not collide with a published one");
    let closed = index(&store);
    assert_eq!(closed.len(), 1, "one row per start after it closes");
    assert_eq!(closed[0].0, first[0].0);
}

/// Each bundle in the store, by key, and the rows of its days' indexes, each a start and the bundle it names.
fn bundles_and_rows(store: &Memory) -> (BTreeSet<String>, Vec<(i64, String)>) {
    let (indexes, bundles): (Vec<String>, Vec<String>) = store
        .keys()
        .into_iter()
        .filter(|k| k.contains("/bundles/"))
        .partition(|k| k.ends_with("/index"));
    let rows = indexes
        .iter()
        .flat_map(|k| {
            let o = store.get(k).expect("get").expect("listed");
            replica::history::DayIndex::read(&o.bytes)
                .expect("index")
                .bundles
        })
        .map(|(start, key, _)| (start, key))
        .collect();
    (bundles.into_iter().collect(), rows)
}

/// #10267: a busy hour, its open minute published every five seconds. The store keeps the bundle of each finished minute
/// and, of the open one, the newest and those younger than the grace; a reader reads what the index it holds names for
/// as long as the grace.
#[test]
#[allow(clippy::disallowed_methods)] // A start for made-up times; no clock is read after it.
fn i10267_a_busy_hour_keeps_each_minute_once_and_a_few_copies_of_the_open_one() {
    let grace = std::time::Duration::from_secs(60);
    let began = std::time::Instant::now();
    let store = Memory::default();
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        1,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let mut a = opened(&store, &w.header, root, &kind);
    let (mut n, mut gone, mut readers) = (0u64, 0, std::collections::VecDeque::new());
    for five in 0..720u64 {
        for t in five * 5..five * 5 + 5 {
            script::tick(&mut w, t * 20, 2, 0);
        }
        for p in queue.borrow_mut().drain(..) {
            a.push(n, p).expect("archives");
            n += 1;
        }
        a.publish_open().expect("publishes");
        let now = std::time::Duration::from_secs(five * 5);
        gone += a
            .shelf
            .let_go(began + now, grace, |_| BTreeSet::new(), |_| Ok(()))
            .expect("lets go");
        let (bundles, rows) = bundles_and_rows(&store);
        assert_eq!(rows.len() as u64, five / 12 + 1, "a row for each minute");
        assert!(
            bundles.len() <= rows.len() + 12,
            "after {now:?}: {} bundles of {} minutes",
            bundles.len(),
            rows.len()
        );
        readers.push_back((now, rows));
        while readers.front().is_some_and(|(at, _)| *at + grace < now) {
            readers.pop_front();
        }
        for (at, rows) in &readers {
            for (_, key) in rows {
                assert!(bundles.contains(key), "{key}, by the index of {at:?}");
            }
        }
    }
    assert!(gone > 600, "{gone} older copies went");
    // The world stands still: the last ones go too, and each minute is there once, as the index names it.
    let still = began + std::time::Duration::from_secs(3600) + grace;
    a.shelf
        .let_go(still, grace, |_| BTreeSet::new(), |_| Ok(()))
        .expect("lets go");
    let (bundles, rows) = bundles_and_rows(&store);
    assert_eq!(bundles, rows.into_iter().map(|(_, k)| k).collect());
    assert_eq!(bundles.len(), 60);
}

/// #10267: a store that refused for a while has many copies due at once: each call removes sixteen, and one that another
/// index names stays as long as it does.
#[test]
#[allow(clippy::disallowed_methods)] // A start for made-up times; no clock is read after it.
fn many_older_copies_go_a_few_at_a_time_and_none_another_index_names() {
    let grace = std::time::Duration::from_secs(60);
    let began = std::time::Instant::now();
    let store = Memory::default();
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        1,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let mut a = opened(&store, &w.header, root, &kind);
    let mut n = 0u64;
    for second in 0..40u64 {
        script::tick(&mut w, second * 20, 2, 0);
        for p in queue.borrow_mut().drain(..) {
            a.push(n, p).expect("archives");
            n += 1;
        }
        a.publish_open().expect("publishes");
    }
    let (all, rows) = bundles_and_rows(&store);
    let named: BTreeSet<String> = rows.into_iter().map(|(_, k)| k).collect();
    let older: Vec<&String> = all.difference(&named).collect();
    assert!(older.len() > 2 * archive::LET_GO_MOST, "{}", older.len());
    let elsewhere = BTreeSet::from([older[0].clone()]);
    let mut go = |s: u64, named: &BTreeSet<String>| {
        let at = began + std::time::Duration::from_secs(s);
        a.shelf
            .let_go(at, grace, |_| named.clone(), |_| Ok(()))
            .expect("goes")
    };
    assert_eq!(go(0, &elsewhere), 0);
    let mut went = Vec::new();
    while let Some(k) = Some(go(60, &elsewhere)).filter(|k| *k > 0) {
        went.push(k);
    }
    assert_eq!(went.iter().sum::<usize>(), older.len() - 1);
    let (last, full) = went.split_last().expect("some went");
    assert!(full.iter().all(|k| *k == archive::LET_GO_MOST), "{went:?}");
    assert!(*last <= archive::LET_GO_MOST);
    let mut left = named.clone();
    left.extend(elsewhere);
    assert_eq!(bundles_and_rows(&store).0, left);
    // The other index named it until now: a reader who has that one may still come for it.
    assert_eq!(go(119, &BTreeSet::new()), 0, "a grace once more");
    assert_eq!(go(120, &BTreeSet::new()), 1, "nobody names it any more");
    assert_eq!(bundles_and_rows(&store).0, named);
}

/// A stored bundle, read.
fn bundle_of(stored: &[u8]) -> Bundle {
    let bytes = archive::bundle_body(stored).expect("inflates");
    Bundle::read(&bytes).expect("a bundle")
}

/// #10267: a minute, once begun, is never opened again. Two busy minutes, and on the second one's first tick a record a
/// tick older than the one before it (#10251): it stands in the second, and the first is what it was.
#[test]
fn i10267_a_record_a_tick_back_over_a_minutes_border_leaves_both_minutes_whole() {
    const SECOND: i64 = 1_000_000;
    let two_minutes = |a: &mut Archiver<&Memory>,
                       store: &Memory,
                       header: &Header,
                       mut n: u64,
                       part: &mut dyn FnMut(i64, u64) -> Vec<u8>| {
        let minutes = || -> Vec<(i64, Bundle)> {
            let (_, rows) = bundles_and_rows(store);
            let read = |key: &str| store.get(key).expect("get").expect("stored").bytes;
            rows.iter()
                .map(|(start, key)| (*start, bundle_of(&read(key))))
                .collect()
        };
        let mut push = |a: &mut Archiver<&Memory>, at| {
            a.push(n, part(at, n)).expect("archives");
            a.publish_open().expect("publishes");
            n += 1;
        };
        push(a, 60 * SECOND);
        let start = minutes()[0].0;
        for at in (1..60)
            .map(|s| start + s * SECOND)
            .filter(|at| *at > 60 * SECOND)
        {
            push(a, at);
        }
        let before = minutes();
        let [(_, first)] = before.as_slice() else {
            panic!("one minute")
        };
        let next = start + 60 * SECOND;
        push(a, next);
        push(a, next - 50_000);
        for s in 1..60 {
            push(a, next + s * SECOND);
        }
        a.flush().expect("flushes");
        let after = minutes();
        let starts: Vec<i64> = after.iter().map(|(start, _)| *start).collect();
        assert_eq!(starts, [start, next]);
        assert!(first.records() > 50);
        assert_eq!(after[0].1.hash(), first.hash(), "the first is what it was");
        assert_eq!(
            after[1].1.records(),
            61,
            "and the second holds every record"
        );
        // Both play as a page plays them, the late record at the second one's start.
        for ((start, b), late) in after.iter().zip([0, 1]) {
            let to = start + 60 * SECOND - 1;
            let played = Timeline::read(header.stored(), b.bytes(), &b.hash(), *start, to);
            assert_eq!(played.expect("plays").stats.late.count, late);
        }
    };

    let mut w = script::World::new();
    let node = w.tree.node(w.tree.root()).expect("root");
    let (root, kind) = (node.id(), node.kind().clone());
    let store = Memory::default();
    let mut a = opened(&store, &w.header, root, &kind);
    let header = w.header.clone();
    two_minutes(&mut a, &store, &header, 0, &mut |at, value| {
        w3c_set(&header, &mut w.tree, at, value)
    });

    let (_scratch, mut fork, base) = w3c_fork("i10267");
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).expect("opens");
    a.push(0, fork.head.clone()).expect("archives");
    let header = fork.header.clone();
    two_minutes(&mut a, &store, &header, 1, &mut |at, value| {
        let raw = w3c_set(&header, &mut fork.tree, at, value);
        w3c_append(&mut fork, &raw);
        raw
    });
}

/// A running world's store at a start, over what the last run left: a finished minute or a day's index that is there
/// already is written over, as `worldd` writes it.
#[derive(Clone, Copy)]
struct Restarted<'a>(&'a Memory);

impl Store for Restarted<'_> {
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

/// #10267: what is refused stays and goes later; nothing goes while another holds the claim; the last minute of a day
/// goes like any other; and what a stop leaves goes with the next start.
#[test]
#[allow(clippy::disallowed_methods)] // A start for made-up times; no clock is read after it.
fn i10267_an_older_copy_that_stays_goes_later_or_with_the_next_start() {
    let began = std::time::Instant::now();
    let store = Memory::default();
    let go = |a: &mut Archiver<&Memory>, s: u64, ours: bool| {
        let (at, grace) = (
            began + std::time::Duration::from_secs(s),
            std::time::Duration::from_secs(60),
        );
        a.shelf.let_go(
            at,
            grace,
            |_| BTreeSet::new(),
            |_| match ours {
                true => Ok(()),
                false => Err(Refusal {
                    name: "claim-taken",
                    detail: String::new(),
                }),
            },
        )
    };
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        1,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    let mut a = opened(&store, &w.header, root, &kind);
    let mut parts = Vec::new();
    let mut run = |a: &mut Archiver<&Memory>, seconds: std::ops::Range<u64>| {
        for t in seconds {
            script::tick(&mut w, t * 20, 2, 0);
        }
        for p in queue.borrow_mut().drain(..) {
            a.push(parts.len() as u64, p.clone()).expect("archives");
            parts.push(p);
        }
        a.publish_open().expect("publishes");
        bundles_and_rows(&store)
    };
    // The world began in its first minute, which has its own bundle. Midnight falls between the second run and the third.
    run(&mut a, 86_390..86_394);
    let (two, before) = run(&mut a, 86_394..86_398);
    assert_eq!((two.len(), before.len()), (3, 2), "one of them older");
    let (five, rows) = run(&mut a, 86_400..86_404);
    assert_eq!((five.len(), rows.len()), (5, 3), "two of them older");
    let named: BTreeSet<String> = rows.into_iter().map(|(_, k)| k).collect();
    let held = || bundles_and_rows(&store).0;
    assert_eq!(go(&mut a, 0, true).expect("looks"), 0);
    assert_eq!(go(&mut a, 59, true).expect("looks"), 0);
    let e = go(&mut a, 60, false).expect_err("another holds the claim");
    assert_eq!(e.name, "claim-taken");
    store.set_reachable(false);
    assert_eq!(go(&mut a, 119, true).expect("not due again yet"), 0);
    let e = go(&mut a, 120, true).expect_err("the store does not answer");
    assert_eq!(e.name, "store-unreachable");
    store.set_reachable(true);
    assert_eq!(held(), five, "nothing went");
    assert_eq!(go(&mut a, 179, true).expect("not due again yet"), 0);
    assert_eq!(go(&mut a, 180, true).expect("they go"), 2);
    assert_eq!(held(), named);
    // Two more, and the world stops before they go: the next start removes them once their minute is over.
    run(&mut a, 86_404..86_406);
    let (left, _) = run(&mut a, 86_406..86_408);
    assert_eq!(left.len(), 5, "two of them older");
    drop(a);
    let mut a = Archiver::open(Restarted(&store), PREFIX, &w.header, root, kind).expect("opens");
    a.packer.set_target(20_000);
    for t in 86_460..86_462u64 {
        script::tick(&mut w, t * 20, 2, 0);
    }
    parts.append(&mut queue.borrow_mut());
    for (n, p) in parts.iter().enumerate() {
        a.push(n as u64, p.clone()).expect("archives again");
    }
    a.publish_open().expect("publishes");
    let (bundles, rows) = bundles_and_rows(&store);
    assert_eq!(rows.len(), 4, "four minutes");
    assert_eq!(bundles, rows.into_iter().map(|(_, k)| k).collect());
}

/// #10197: a ground that is not large stands in its history as it did before any ground was named by files, in a world
/// that keeps tiles in blocks and in one from before: these sums are the ones of the archive as it was then.
#[test]
fn i10197_a_small_grounds_history_is_the_bytes_it_was() {
    use replica::effects::{Body, Change, ChangeRec};
    const SIZE: u64 = 24;
    const TILES: u64 = 25;
    let tile = |x: i64, z: i64, up: i32| {
        let heights = (0..25).flat_map(|p| (p * 10 * (x as i32 + 1) + up).to_le_bytes());
        Value::Array(vec![
            Value::Uint(x as u64),
            Value::Uint(z as u64),
            Value::Bytes(heights.collect()),
            Value::Bytes(vec![(z % 2) as u8; 16]),
        ])
    };
    // 49 squares of 4 by 4 tiles, a tile in each: as many as a ground told whole has.
    let rows = (0..7).flat_map(|z| (0..7).map(move |x| (x * 4, z * 4)));
    let rows: Vec<Value> = rows.map(|(x, z)| tile(x, z, 0)).collect();
    let sums = [false, true].map(|blocks| {
        let mut w = script::World::new();
        if blocks {
            w.header = w.header.beginning(1).expect("a header");
        }
        let (header, zone) = (w.header.clone(), w.header.zone);
        let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
        let store = Memory::default();
        let mut a = opened(&store, &header, zone, &kind);
        let set = |field, to| Change::Set {
            node: zone,
            field,
            to,
            by: None,
        };
        let put = |rows| Change::Rows {
            node: zone,
            field: TILES,
            rows,
            len: None,
        };
        let entries = [
            vec![
                set(SIZE, Value::Uint(64_000)),
                set(TILES, Value::Array(rows.clone())),
            ],
            vec![put(vec![tile(4, 8, 500)])],
            vec![put(vec![tile(4, 8, 0), tile(24, 24, 9)])],
            vec![set(SIZE, Value::Uint(32_000)), put(vec![tile(0, 0, 3)])],
            vec![set(77, Value::Uint(1))],
        ];
        for (n, changes) in entries.into_iter().enumerate() {
            let rec = |change| ChangeRec {
                change,
                rest: Default::default(),
            };
            let body = Body::Changes(changes.into_iter().map(rec).collect());
            let part = w3c_change(&header, &mut w.tree, n as i64 * 60_000_000, body);
            a.push(n as u64, part).expect("archives");
            a.publish_open().expect("publishes");
        }
        a.flush().expect("flushes");
        assert!(!store.keys().iter().any(|k| k.contains("/f/")));
        m20_store_sum(&store)
    });
    println!("a small ground's history: {sums:?}");
    let was = [
        "b7258babdbaf6944500a0590c256148aeda7e88a6f834b44cdbf83260fa934de",
        "77957202107da60389d7fe48d9160b2aa9a66eb30d4cedc07dfadd665732b5d2",
    ];
    assert_eq!(sums, was);
}

/// Every object the archive wrote, its keys and bytes, as one SHA-256: what M20 (#5554) pins, so the based bundler
/// writes the same bytes after it stopped copying the whole world per record and per effect.
fn m20_store_sum(store: &Memory) -> String {
    store_sum(store, |_, bytes| Some(bytes))
}

/// [`m20_store_sum`] of a fork's store but for what its head set down (#8801). A fork takes its parent's bodies away,
/// and the world sets down the cup each of the ten held: the public event index has those ten rows, and nothing else
/// in the store is other than it was before it had them.
fn m20_store_sum_but_the_ten_cups(store: &Memory) -> String {
    use replica::effects::Actor;
    use replica::history::events::{Counts, EventIndex};
    const SET_DOWN: &str = "souls:set-down";
    let (mut cups, mut counted) = (std::collections::BTreeSet::new(), Vec::new());
    let sum = store_sum(store, |key, bytes| {
        if key.contains("history/everyone/events/") {
            let mut index = EventIndex::read(&bytes).unwrap();
            index.rows.retain(|r| {
                let cup = r.kind.as_str() == SET_DOWN;
                if cup {
                    assert_eq!(r.actor, Actor::World);
                    assert!(cups.insert(r.node), "each cup once");
                }
                !cup
            });
            (!index.rows.is_empty()).then(|| index.to_bytes().unwrap())
        } else if key.contains("history/everyone/counts/") {
            let mut level = Counts::read(&bytes).unwrap();
            level.counts.retain(|(_, kind), n| {
                let cup = kind.as_str() == SET_DOWN;
                if cup {
                    counted.push(*n);
                }
                !cup
            });
            (!level.counts.is_empty()).then(|| level.to_bytes().unwrap())
        } else {
            Some(bytes)
        }
    });
    assert_eq!(cups.len(), 10, "the cup each body held");
    assert_eq!(counted, [10, 10], "in the day's counts and the year's");
    sum
}

/// The sum of every object, each as `of` gives it; one it gives nothing for is left out.
fn store_sum(store: &Memory, mut of: impl FnMut(&str, Vec<u8>) -> Option<Vec<u8>>) -> String {
    let mut all = Vec::new();
    for key in store.keys() {
        let Some(bytes) = of(&key, store.get(&key).unwrap().unwrap().bytes) else {
            continue;
        };
        all.extend(key.as_bytes());
        all.extend((bytes.len() as u64).to_le_bytes());
        all.extend(bytes);
    }
    to_hex(&replica::ids::sha256(&all))
}

/// One record of several effects, applied to the fork's tree and appended to its log.
fn m20_part(
    fork: &mut sim::checkpoint::fork::Forked,
    effects: Vec<(
        i64,
        replica::ids::Id,
        replica::world_model::Audience,
        replica::effects::Body,
    )>,
) -> Vec<u8> {
    use replica::effects::{Actor, Cause, Effect, Envelope, Part};
    use replica::encode::{Value, encode};
    let first = fork.tree.next();
    let effects = effects
        .into_iter()
        .enumerate()
        .map(|(i, (at, node, audience, body))| {
            Effect {
                envelope: Envelope {
                    sequence: first + i as u64,
                    at,
                    node,
                    audience,
                    cause: Cause::World,
                    actor: Actor::World,
                },
                body,
                events: None,
                rest: Default::default(),
            }
            .to_value()
        })
        .collect();
    let bytes = encode(&Value::Map(
        [
            (1, Value::Bytes(fork.header.hash().to_bytes())),
            (2, Value::Array(effects)),
        ]
        .into(),
    ))
    .unwrap();
    fork.tree
        .apply(&fork.header, &Part::read(&bytes).unwrap())
        .unwrap();
    w3c_append(fork, &bytes);
    bytes
}

/// M20 (#5554): a recorded fork history of public and private changes, sampled and thinned motion, records of
/// several effects, open windows published mid-minute and a reopen that derives the public history again; its
/// bundles and indices are pinned byte for byte to what the whole-world bundler wrote.
#[test]
fn m20_a_fork_history_bundles_byte_identical_to_the_whole_world_bundler() {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::encode::Value;
    use replica::ids::{Id, Scope};
    use replica::pose::{HandOff, Owner, Vec3};
    use replica::world_model::Audience;
    let (_scratch, mut fork, base) = w3c_fork("m20");
    let h = fork.header.clone();
    let private = Id::new(Scope([0x6a; 16]), 1).unwrap();
    let room = fork
        .tree
        .to_state()
        .nodes
        .iter()
        .find(|(id, n)| **id != h.zone && n.kind.as_str().starts_with("souls:room@"))
        .map(|(id, _)| *id)
        .unwrap();
    let kind = |plain: &str| {
        h.kinds
            .iter()
            .find(|k| k.as_str().starts_with(plain))
            .unwrap()
            .clone()
    };
    let cup = fork.minter.mint().unwrap();
    let hidden = fork.minter.mint().unwrap();
    let create = |node, kind, audience| ChangeRec {
        change: Change::Create {
            node,
            kind,
            pose: script::world::pose(room, None, 0),
            audience,
            fields: Default::default(),
        },
        rest: Default::default(),
    };
    let set = |node, field, to| {
        Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field,
                to,
                by: None,
            },
            rest: Default::default(),
        }])
    };
    let motion = |at, x| {
        Body::Changes(vec![ChangeRec {
            change: Change::Motion(HandOff {
                node: cup,
                at,
                from: Owner::Mover,
                to: Owner::Mover,
                pose: script::world::pose(room, None, x),
                linear: Vec3::new(17, 0, 0),
                angular: Vec3::ZERO,
            }),
            rest: Default::default(),
        }])
    };
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    let mut n = 0u64;
    let mut push = |a: &mut Archiver<&Memory>, raw: Vec<u8>| {
        a.push(n, raw).unwrap();
        n += 1;
    };
    push(&mut a, fork.head.clone());
    let made = m20_part(
        &mut fork,
        vec![
            (
                60_000_000,
                room,
                Audience::Everyone,
                Body::Changes(vec![create(cup, kind("souls:cup@"), Audience::Everyone)]),
            ),
            (
                60_000_000,
                room,
                Audience::Of(private),
                Body::Changes(vec![create(
                    hidden,
                    kind("souls:body@"),
                    Audience::Of(private),
                )]),
            ),
        ],
    );
    push(&mut a, made);
    for i in 0..240u64 {
        let at = 60_500_000 + i as i64 * 1_500_000;
        let x = (i % 9) as i64;
        let effects = match i % 4 {
            0 => vec![
                (at, cup, Audience::Everyone, motion(at, x)),
                (
                    at,
                    h.zone,
                    Audience::Everyone,
                    set(h.zone, 77, Value::Uint(i)),
                ),
            ],
            1 => vec![(
                at,
                hidden,
                Audience::Of(private),
                set(hidden, 99, Value::Uint(i)),
            )],
            2 => vec![
                (at, cup, Audience::Everyone, motion(at, x)),
                (
                    at + 100_000,
                    cup,
                    Audience::Everyone,
                    motion(at + 100_000, x + 1),
                ),
            ],
            _ => vec![
                (at, cup, Audience::Everyone, motion(at, x)),
                (
                    at,
                    hidden,
                    Audience::Of(private),
                    set(hidden, 99, Value::Uint(i)),
                ),
                (at, cup, Audience::Everyone, set(cup, 78, Value::Uint(i))),
            ],
        };
        let raw = m20_part(&mut fork, effects);
        push(&mut a, raw);
        if i % 37 == 36 {
            a.publish_open().unwrap();
        }
        if i == 120 {
            a.flush().unwrap();
            a = Archiver::open_based(&store, PREFIX, &base).unwrap();
        }
    }
    a.flush().unwrap();
    drop(a);
    let f = fetch(&store, PREFIX).unwrap();
    assert_eq!(
        state_hash(&mut restore(&f).unwrap()).unwrap(),
        state_hash(&mut fork.tree).unwrap()
    );
    let stored = stored_bundles(&store, PREFIX, &f).unwrap();
    assert!(stored.len() >= 6, "a bundle a minute: {}", stored.len());
    assert_eq!(stored, rebuild_bundles(&f, Default::default()).unwrap());
    let mut again = Vec::new();
    for b in rebuild_bundles(&f, Default::default()).unwrap() {
        again.extend(b.bytes());
    }
    // #8939 and #8923 moved the store's sum: the reopen removes the bundles the last run left that its remake did not
    // write again, and observed bundles are format 3 with bucketed digests. #8923 alone moved the bundles made again.
    assert_eq!(
        (
            m20_store_sum_but_the_ten_cups(&store),
            to_hex(&replica::ids::sha256(&again))
        ),
        (
            "24a4653a0caf54450f797dc8db4cf7d18896e2b2c1be403eff703affd48e8a43".to_owned(),
            "06912c4d02f9e16d8b73e67cb784ebe67b4b916470918e72dfd59a411fa21e2d".to_owned()
        ),
        "the store and the bundles made again, as the whole-world bundler wrote them"
    );
}

/// M20 (#5554), on a recorded fork (`ARCHIVE_WORLD`, a forked world's folder, as `worldd fork` and `serve` leave
/// it): its log since the fork archived from its original base as `serve` does, into a store in memory. Prints the
/// SHA-256 of every object written and of the bundles made again, to compare one build's with another's.
/// `ARCHIVE_WORLD=<world> cargo test --release -p archive --test archive -- --ignored --nocapture m20_recorded`
#[test]
#[ignore = "needs a recorded fork's folder"]
fn m20_recorded_fork_archived_and_made_again() {
    // Run by hand with the variable set; without it the test fails rather than passing having checked nothing (#7684).
    let dir = std::env::var("ARCHIVE_WORLD")
        .expect("ARCHIVE_WORLD names a recorded fork's folder (see the doc above)");
    let dir = std::path::Path::new(&dir);
    let header = std::fs::read(dir.join("header")).unwrap();
    let ckpt = std::fs::read(dir.join("checkpoints/ckpt-00000000000000000000")).unwrap();
    let base = archive::Base::read(&header, &ckpt).unwrap();
    let log = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    for (i, raw) in log.records.iter().enumerate() {
        a.push(log.first + i as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    drop(a);
    drop(Archiver::open_based(&store, PREFIX, &base).unwrap());
    let f = fetch(&store, PREFIX).unwrap();
    let effects: usize = log
        .records
        .iter()
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(r).unwrap().effects.len())
        .sum();
    let stored = stored_bundles(&store, PREFIX, &f).unwrap();
    let again = rebuild_bundles(&f, Default::default()).unwrap();
    assert_eq!(stored, again);
    let mut all = Vec::new();
    for b in &again {
        all.extend(b.bytes());
    }
    println!(
        "m20: {} records, {effects} effects, {} bundles ({} bytes); store sha256 {}, bundles sha256 {}",
        log.records.len(),
        again.len(),
        all.len(),
        m20_store_sum(&store),
        to_hex(&replica::ids::sha256(&all))
    );
}

/// #9833: an archive that is no fork's checks the records a start sends again as well: those its closed objects hold are
/// taken, and the first that differs is refused by its number, with nothing added.
#[test]
fn records_sent_again_to_an_unbased_archive_are_checked_against_the_store() {
    // Twelve ticks of one world; from the eighth on, `movers` bodies step in each.
    let life = |movers: usize| {
        let made = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Vec<u8>>::new()));
        let logged = std::rc::Rc::clone(&made);
        let logger = Box::new(move |b: &[u8]| logged.borrow_mut().push(b.to_vec()));
        let mut w = script::world(1, 2, Some(logger));
        for t in 0..12u64 {
            script::tick(&mut w, t * 20, if t < 8 { 2 } else { movers }, 0);
        }
        let parts = made.borrow().clone();
        (w, parts)
    };
    let ((w, one), (_, other)) = (life(2), life(3));
    let shared = one.iter().zip(&other).take_while(|(a, b)| a == b).count();
    assert!(shared > 3 && shared < one.len(), "{shared} shared");
    let node = w.tree.node(w.tree.root()).unwrap();
    let store = Memory::default();
    let open = || {
        let (root, kind) = (node.id(), node.kind().clone());
        let mut a = Archiver::open(&store, PREFIX, &w.header, root, kind).unwrap();
        a.packer.set_target(1);
        a
    };
    let private = || {
        let keys = store.keys().into_iter();
        keys.filter(|k| k.contains("archive/"))
            .map(|k| (store.get(&k).unwrap().unwrap().bytes, k))
            .collect::<Vec<_>>()
    };
    let mut a = open();
    for (n, raw) in one.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    let held = private();
    // A start whose log is the archived one, and one whose log was cut.
    let mut a = open();
    for (n, raw) in one.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    let mut a = open();
    a.resume_public(3).unwrap();
    for (n, raw) in one.iter().enumerate().skip(3) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    assert_eq!(private(), held);
    let mut a = open();
    for (n, raw) in other[..shared].iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    let e = a.push(shared as u64, other[shared].clone()).unwrap_err();
    let want = format!("record {shared} is archived with other bytes");
    assert_eq!((e.name, e.detail), ("archive-source-mismatch", want));
    assert_eq!(private(), held);
}

/// M20 (#5554): a start sends again the records since the log's last cut. Reopened, a based archive takes each one
/// spread over several closed objects (read back from the store, not kept in memory) and refuses one that differs.
#[test]
fn m20_records_sent_again_over_several_objects_are_checked_against_the_store() {
    let (_scratch, mut fork, base) = w3c_fork("m20-again");
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    a.packer.set_target(1);
    let mut sent = vec![fork.head.clone()];
    for i in 0..12u64 {
        let raw = w3c_set(
            &fork.header,
            &mut fork.tree,
            60_000_000 + i as i64 * 1_000_000,
            i,
        );
        w3c_append(&mut fork, &raw);
        sent.push(raw);
    }
    for (n, raw) in sent.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    drop(a);
    let objects = store
        .keys()
        .iter()
        .filter(|k| k.contains("archive/obj/"))
        .count();
    assert!(objects >= 3, "several closed objects: {objects}");
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    for (n, raw) in sent.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    assert_eq!(
        a.push(3, sent[4].clone()).unwrap_err().name,
        "archive-source-mismatch"
    );
    assert_eq!(
        a.push(1, sent[1].clone()).map_err(|e| e.name),
        Ok(()),
        "an earlier object, read back after a later one"
    );
    let next = w3c_set(&fork.header, &mut fork.tree, 80_000_000, 99);
    w3c_append(&mut fork, &next);
    a.push(sent.len() as u64, next.clone()).unwrap();
    a.push(3, sent[3].clone()).unwrap();
    a.flush().unwrap();
    assert_eq!(
        a.push(sent.len() as u64, next).map_err(|e| e.name),
        Ok(()),
        "a record sent again after its object closed"
    );
    let f = fetch(&store, PREFIX).unwrap();
    assert_eq!(
        state_hash(&mut restore(&f).unwrap()).unwrap(),
        state_hash(&mut fork.tree).unwrap()
    );
}

/// A field its kind keeps to some is in no bundle of a fork's when the archiver is given the kept fields: not as the
/// thing is made, nor as it is set; a field beside it is in them. Given none, the bundles are as a build from before
/// makes them.
#[test]
fn a_forks_bundles_tell_nothing_of_a_kept_field() {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::encode::Value;
    use replica::history::events::{ClosedKinds, KeptFields};
    use replica::views::Redactions;
    use replica::world_model::Audience;
    let run = |tag: &str, kept: Option<KeptFields>| {
        let (_scratch, mut fork, base) = w3c_fork(tag);
        let h = fork.header.clone();
        let kind = h
            .kinds
            .iter()
            .find(|k| k.as_str().starts_with("souls:cup@"));
        let cup = fork.minter.mint().unwrap();
        let word = |w: &str| Value::Bytes(w.as_bytes().to_vec());
        let make = Change::Create {
            node: cup,
            kind: kind.expect("a cup").clone(),
            pose: script::world::pose(h.zone, None, 0),
            audience: Audience::Everyone,
            fields: [(41, word("kept-as-made")), (42, word("open-as-made"))].into(),
        };
        let set = |field, to: &str| Change::Set {
            node: cup,
            field,
            to: word(to),
            by: None,
        };
        let mut raws = vec![fork.head.clone()];
        let changes = [make, set(41, "kept-when-set"), set(42, "open-when-set")];
        for (at, change) in (60..).zip(changes) {
            // A thing is made at its place, and written at itself.
            let node = match &change {
                Change::Create { .. } => h.zone,
                _ => cup,
            };
            let body = Body::Changes(vec![ChangeRec {
                change,
                rest: Default::default(),
            }]);
            let all = Audience::Everyone;
            raws.push(w3c_fork_effect(&mut fork, at * 1_000_000, node, all, body));
        }
        let store = Memory::default();
        let closed = ClosedKinds::default();
        let mut a = Archiver::open_based_keeping(
            &store,
            PREFIX,
            &base,
            Redactions::default(),
            closed.clone(),
            kept.clone(),
            None,
        )
        .unwrap();
        for (n, raw) in raws.iter().enumerate() {
            a.push(n as u64, raw.clone()).unwrap();
        }
        a.flush().unwrap();
        let f = fetch(&store, PREFIX).unwrap();
        let stored = stored_bundles(&store, PREFIX, &f).unwrap();
        let again = archive::rebuild_bundles_keeping(&f, Redactions::default(), closed, kept);
        assert_eq!(stored, again.unwrap(), "made again the same");
        move |w: &str| {
            let has = |b: &replica::history::Bundle| {
                b.bytes().windows(w.len()).any(|x| x == w.as_bytes())
            };
            stored.iter().filter(|b| has(b)).count()
        }
    };
    let kept: KeptFields = std::sync::Arc::new([("souls:cup".to_owned(), [41].into())].into());
    let with = run("kept-fields", Some(kept));
    assert!(
        with("open-as-made") > 0 && with("open-when-set") > 0,
        "a field beside it is told"
    );
    assert_eq!(
        with("kept-as-made"),
        0,
        "the kept field as the thing is made"
    );
    assert_eq!(with("kept-when-set"), 0, "the kept field as it is set");
    let without = run("kept-fields-off", None);
    assert!(
        without("kept-as-made") > 0 && without("kept-when-set") > 0,
        "as a build from before makes them"
    );
}

/// A store that keeps what was asked of it, each call's name and key, and whose list says of each object what `tags`
/// makes of its bytes.
struct Asked {
    store: Memory,
    tags: fn(&[u8]) -> Tag,
    calls: RefCell<Vec<(&'static str, String)>>,
    /// Whether the answer to a delete is lost once it is done.
    lost: Cell<bool>,
}

impl Asked {
    fn note(&self, call: &'static str, key: &str) {
        self.calls.borrow_mut().push((call, key.to_owned()));
    }

    /// The calls for a bundle, no day's index, since the last time this was asked.
    fn for_bundles(&self) -> Vec<(&'static str, String)> {
        let calls = self.calls.take().into_iter();
        calls
            .filter(|(call, k)| {
                *call != "list" && k.contains("/bundles/") && !k.ends_with("/index")
            })
            .collect()
    }

    /// Every public object, by its key.
    fn public(&self) -> std::collections::BTreeMap<String, Vec<u8>> {
        let keys = self.store.keys().into_iter();
        keys.filter(|k| !k.contains("/archive/"))
            .map(|k| {
                let bytes = self.store.get(&k).unwrap().unwrap().bytes;
                (k, bytes)
            })
            .collect()
    }

    /// `bytes` at `key`, whatever is there.
    fn lay(&self, key: &str, bytes: &[u8]) {
        self.store.delete(key).unwrap();
        self.store.put(key, bytes, When::Absent).unwrap();
    }
}

impl Store for Asked {
    fn get(&self, key: &str) -> archive::R<Option<directoryd::directory::store::Object>> {
        self.note("get", key);
        self.store.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> archive::R<String> {
        self.note("put", key);
        match self.store.put(key, bytes, when) {
            // As a served world's store does: a public object that has no hash in its key is written over.
            Err(e)
                if e.name == "precondition-failed"
                    && when == When::Absent
                    && !key.contains("/archive/")
                    && !key.contains('-') =>
            {
                let there = self.get(key)?.expect("it is there");
                if there.bytes == bytes {
                    return Ok(there.etag);
                }
                self.store.put(key, bytes, When::Is(&there.etag))
            }
            done => done,
        }
    }
    fn list(&self, prefix: &str) -> archive::R<Vec<String>> {
        self.note("list", prefix);
        self.store.list(prefix)
    }
    fn listed(&self, prefix: &str) -> archive::R<Vec<(String, Tag)>> {
        let one = |k: String| {
            let tag = (self.tags)(&self.store.get(&k)?.expect("listed").bytes);
            Ok((k, tag))
        };
        self.list(prefix)?.into_iter().map(one).collect()
    }
    fn delete(&self, key: &str) -> archive::R<()> {
        self.note("delete", key);
        self.store.delete(key)?;
        match self.lost.get() {
            true => Err(Refusal {
                name: "store-unreachable",
                detail: "staged: the answer is lost".into(),
            }),
            false => Ok(()),
        }
    }
}

/// What a store's list says of an object: its MD5, as R2's does; nothing, as a folder's; or something of its own.
const TAGS: [fn(&[u8]) -> Tag; 3] = [
    |b| Tag(Some((b.len() as u64, md5(b)))),
    |_| Tag::default(),
    |b| Tag(Some((b.len() as u64, to_hex(&replica::ids::sha256(b))))),
];

/// #10008: `run` archives the same world over again, as a start does, on a store whose list says `tags`. Whatever that
/// is, what the store lacks is sent, a minute that no index names is named again, and the public history ends as the
/// first run left it. Where the list says each object's MD5, no minute is sent that is there, nor read back, but for the
/// newest: a fork's is still open, and is published as it stands.
fn i10008_a_run_over_again_sends_what_is_not_there(tags: fn(&[u8]) -> Tag, run: impl Fn(&Asked)) {
    use replica::history::DayIndex;
    let store = Asked {
        store: Memory::default(),
        tags,
        calls: RefCell::default(),
        lost: Cell::default(),
    };
    let says = tags(b"a") == TAGS[0](b"a");
    let nothing: [(&str, String); 0] = [];
    run(&store);
    let whole = store.public();
    let is_bundle = |k: &&String| k.contains("/bundles/") && !k.ends_with("/index");
    let bundles: Vec<String> = whole.keys().filter(is_bundle).cloned().collect();
    assert!(bundles.len() >= 4, "several minutes: {bundles:?}");
    let newest = bundles.last().unwrap();
    let closed = || {
        let calls = store.for_bundles().into_iter();
        calls.filter(|(_, k)| k != newest).collect::<Vec<_>>()
    };
    closed();

    run(&store);
    match says {
        true => assert_eq!(closed(), nothing, "no closed minute again"),
        false => assert_eq!(closed().len(), 2 * (bundles.len() - 1), "each compared"),
    }
    assert!(store.public() == whole, "and the same history");

    let lost = [&bundles[0], &bundles[2]];
    for key in lost {
        store.store.delete(key).unwrap();
    }
    run(&store);
    if says {
        let sent = lost.map(|k| ("put", k.clone()));
        assert_eq!(closed(), sent, "what the store lacks");
    }
    assert!(store.public() == whole, "and the same history");

    let day = format!("{}index", &bundles[0][..bundles[0].rfind('/').unwrap() + 1]);
    let mut index = DayIndex::read(&whole[&day]).unwrap();
    index.bundles.truncate(1);
    store.lay(&day, &index.to_bytes().unwrap());
    closed();
    run(&store);
    if says {
        assert_eq!(closed(), nothing, "they are there");
    }
    assert!(store.public() == whole, "and the index names them again");

    // A minute that is another's by one bit, which only a key without a hash can be: it is written over.
    if !bundles[1].contains('-') {
        let mut bad = whole[&bundles[1]].clone();
        bad[9] ^= 1;
        store.lay(&bundles[1], &bad);
        run(&store);
        assert!(store.public() == whole, "the minute is as it was made");
    }
}

#[test]
fn i10008_a_world_started_again_sends_only_the_minutes_that_are_not_there() {
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        3,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    for t in (0..360u64).chain(86_400..86_430) {
        script::tick(&mut w, t * 20, 5, 7 * 20);
    }
    let parts = queue.borrow_mut().drain(..).collect::<Vec<_>>();
    let root = w.tree.node(w.tree.root()).expect("root").id();
    let kind = w.tree.node(w.tree.root()).expect("root").kind().clone();
    // From its log's first part, and from a cut: the parts before it come from the archive's closed objects.
    let cut = parts.len() - 20;
    for (cut, tags) in [(0, TAGS[0]), (cut, TAGS[0]), (cut, TAGS[1]), (cut, TAGS[2])] {
        i10008_a_run_over_again_sends_what_is_not_there(tags, |store| {
            let mut a = Archiver::open(store, PREFIX, &w.header, root, kind.clone()).unwrap();
            a.packer.set_target(20_000);
            let from = if a.durable_cursor() == 0 { 0 } else { cut };
            a.resume_public(from as u64).unwrap();
            for (n, p) in parts.iter().enumerate().skip(from) {
                a.push(n as u64, p.clone()).unwrap();
            }
            a.flush().unwrap();
        });
    }
}

#[test]
fn i10008_a_fork_started_again_sends_only_the_minutes_that_are_not_there() {
    use replica::effects::{Body, Change, ChangeRec};
    use replica::world_model::Audience;
    let (_scratch, mut fork, base) = w3c_fork("again");
    let zone = fork.header.zone;
    let mut raws = vec![fork.head.clone()];
    for minute in 1..=6u64 {
        let change = Change::Set {
            node: zone,
            field: 77,
            to: Value::Uint(minute),
            by: None,
        };
        let body = Body::Changes(vec![ChangeRec {
            change,
            rest: Default::default(),
        }]);
        let at = minute as i64 * 60_000_000;
        raws.push(w3c_fork_effect(
            &mut fork,
            at,
            zone,
            Audience::Everyone,
            body,
        ));
    }
    for tags in TAGS {
        i10008_a_run_over_again_sends_what_is_not_there(tags, |store| {
            let mut a = Archiver::open_based(store, PREFIX, &base).unwrap();
            for (n, raw) in raws.iter().enumerate().skip(a.source_cursor() as usize) {
                a.push(n as u64, raw.clone()).unwrap();
            }
            a.flush().unwrap();
        });
    }
}

/// #10008 with #10267: a fork is started again while a minute is open. The minute's last copy, which the start found in
/// the store, gives way to one with less in it and is let go. Once the minute holds as much as before, that copy is sent
/// again: what the index names is there, also when the store let the copy go and its answer was `lost`.
#[test]
fn a_copy_let_go_since_the_start_is_sent_again_when_it_is_made_again() {
    for lost in [false, true] {
        a_copy_let_go_is_sent_again(lost);
    }
}

#[allow(clippy::disallowed_methods)] // A start for made-up times; no clock is read after it.
fn a_copy_let_go_is_sent_again(lost: bool) {
    let tag = if lost { "let-go-lost" } else { "let-go" };
    let (_scratch, mut fork, base) = w3c_fork(tag);
    let mut raws = vec![fork.head.clone()];
    for second in 1..=3u64 {
        let at = 60_000_000 + second as i64 * 1_000_000;
        let raw = w3c_set(&fork.header, &mut fork.tree, at, second);
        w3c_append(&mut fork, &raw);
        raws.push(raw);
    }
    let store = Asked {
        store: Memory::default(),
        tags: TAGS[0],
        calls: RefCell::default(),
        lost: Cell::new(lost),
    };
    let start = || {
        let a = Archiver::open_based(&store, PREFIX, &base).unwrap();
        assert_eq!(a.source_cursor(), 0, "its closed objects hold none of it");
        a
    };
    let push = |a: &mut Archiver<&Asked>, parts: std::ops::Range<usize>| {
        for n in parts {
            a.push(n as u64, raws[n].clone()).unwrap();
        }
        a.publish_open().unwrap();
        let (bundles, rows) = bundles_and_rows(&store.store);
        let newest = rows.last().unwrap().1.clone();
        assert!(bundles.contains(&newest), "{newest} is named and there");
        newest
    };
    let last = push(&mut start(), 0..4);

    let mut a = start();
    assert_ne!(push(&mut a, 0..2), last, "less is in it");
    let began = std::time::Instant::now();
    let grace = std::time::Duration::from_secs(60);
    let go = |a: &mut Archiver<&Asked>, at| {
        let gone = a.shelf.let_go(at, grace, |_| BTreeSet::new(), |_| Ok(()));
        gone.map_err(|e| e.name)
    };
    assert_eq!(go(&mut a, began), Ok(0));
    let answer = if lost {
        Err("store-unreachable")
    } else {
        Ok(1)
    };
    assert_eq!(go(&mut a, began + grace), answer);
    assert!(!bundles_and_rows(&store.store).0.contains(&last), "it went");
    assert_eq!(push(&mut a, 2..4), last, "and is made again");
}

/// #12168: a fork's open makes its whole history again. An edge from a checkpoint makes the latest minutes meanwhile: each
/// finished one is the remake's own, byte for byte, and they are named before the open has read its first record.
#[test]
fn i12168_a_forks_latest_minutes_are_there_before_its_open_is_through() {
    use archive::live::Edge;
    use replica::history::DayIndex;
    use replica::history::events::ClosedKinds;
    use replica::views::Redactions;
    let (_scratch, mut fork, base) = w3c_fork("latest");
    let mut raws = vec![fork.head.clone()];
    for n in 1..=60u64 {
        let at = 90_000_000 + n as i64 * 20_000_000;
        let raw = w3c_set(&fork.header, &mut fork.tree, at, n);
        w3c_append(&mut fork, &raw);
        raws.push(raw);
    }
    // The run before was killed: the store names its first minutes, and holds all that its log held until then.
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    for (n, raw) in raws.iter().enumerate().take(40) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    drop(a);
    let whole = Memory::default();
    let mut a = Archiver::open_based(&whole, PREFIX, &base).unwrap();
    for (n, raw) in raws.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    let truth = bundles_and_rows(&whole).1;

    let (tx, rx) = std::sync::mpsc::channel();
    let rx = Cell::new(Some(rx));
    let edge = |_: &&Memory, found: archive::live::Found| {
        let mut tree = base.tree().unwrap();
        sim::checkpoint::replay(&mut tree, &fork.header, &raws[..30], 0).unwrap();
        let nothing = (ClosedKinds::default(), None);
        let words = Redactions::default();
        let mut edge = Edge::based(tree.to_state(), &fork.header, nothing, words, &found);
        for (n, raw) in raws.iter().enumerate().skip(30) {
            edge.feed(n as u64, raw).unwrap();
        }
        tx.send(edge.take(true).unwrap()).unwrap();
        Ok(rx.take())
    };
    let mut a = Archiver::open_based_keeping(
        &store,
        PREFIX,
        &base,
        Redactions::default(),
        ClosedKinds::default(),
        None,
        Some(&edge),
    )
    .unwrap();
    // The open read the 40 records of its closed objects only: the other 20 are the edge's.
    assert_eq!(a.source_cursor(), 40);
    assert_eq!(
        bundles_and_rows(&store).1,
        truth,
        "all is there, as the remake has it"
    );
    let index = store
        .get(&format!("{PREFIX}bundles/00000000/index"))
        .unwrap();
    let index = DayIndex::read(&index.unwrap().bytes).unwrap();
    let last = 90_000_000 + 60 * 20_000_000;
    assert_eq!(index.unsure, [(last, None)]);
    for (n, raw) in raws.iter().enumerate().skip(40) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.caught_up().unwrap();
    a.flush().unwrap();
    assert_eq!(bundles_and_rows(&store).1, truth);
}

/// A store that says to an edge's archiver that the edge has ended, as the remake first stores a minute after `after`.
struct EndsLate<'a> {
    of: &'a Memory,
    after: i64,
    edge: RefCell<Option<std::sync::mpsc::Sender<archive::live::Minutes>>>,
}

impl Store for EndsLate<'_> {
    fn get(&self, key: &str) -> archive::R<Option<Object>> {
        self.of.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> archive::R<String> {
        let start = key.rsplit('/').next().and_then(|n| n.split('-').next());
        let start = start.filter(|_| key.contains("/bundles/"));
        if start.is_some_and(|s| s.parse().is_ok_and(|s: i64| s > self.after)) {
            self.edge.borrow_mut().take();
        }
        self.of.put(key, bytes, when)
    }
    fn list(&self, prefix: &str) -> archive::R<Vec<String>> {
        self.of.list(prefix)
    }
    fn listed(&self, prefix: &str) -> archive::R<Vec<(String, Tag)>> {
        let one = |k: String| {
            let bytes = self.of.get(&k)?.expect("listed").bytes;
            Ok((k, Tag(Some((bytes.len() as u64, md5(&bytes))))))
        };
        self.of.list(prefix)?.into_iter().map(one).collect()
    }
    fn delete(&self, key: &str) -> archive::R<()> {
        self.of.delete(key)
    }
}

/// #12168: an edge that ends while a fork's open goes on: what the open found there of the edge's is named, and stays.
#[test]
fn i12168_a_minute_of_an_edge_that_ends_late_stays_as_long_as_it_is_named() {
    use archive::live::Edge;
    use replica::history::DayIndex;
    use replica::history::events::ClosedKinds;
    use replica::views::Redactions;
    let (_scratch, mut fork, base) = w3c_fork("ends-late");
    let at = |n: u64| 90_000_000 + n as i64 * 20_000_000;
    let mut raws = vec![fork.head.clone()];
    for n in 1..=60u64 {
        let raw = w3c_set(&fork.header, &mut fork.tree, at(n), n);
        w3c_append(&mut fork, &raw);
        raws.push(raw);
    }
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    for (n, raw) in raws.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
    }
    a.flush().unwrap();
    drop(a);
    // The newest minutes are gone from the store, whose closed objects hold their records.
    let key = format!("{PREFIX}bundles/00000000/index");
    let old = store.get(&key).unwrap().unwrap();
    let mut ix = DayIndex::read(&old.bytes).unwrap();
    for (_, k, _) in ix.bundles.split_off(7) {
        store.delete(&k).unwrap();
    }
    let less = ix.to_bytes().unwrap();
    store.put(&key, &less, When::Is(&old.etag)).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let rx = Cell::new(Some(rx));
    let to = 40;
    let late = EndsLate {
        of: &store,
        after: at(to),
        edge: RefCell::new(Some(tx.clone())),
    };
    let tx = Cell::new(Some(tx));
    let edge = |_: &&EndsLate, found: archive::live::Found| {
        let mut tree = base.tree().unwrap();
        sim::checkpoint::replay(&mut tree, &fork.header, &raws[..12], 0).unwrap();
        let nothing = (ClosedKinds::default(), None);
        let words = Redactions::default();
        let mut edge = Edge::based(tree.to_state(), &fork.header, nothing, words, &found);
        for (n, raw) in raws.iter().enumerate().take(to as usize).skip(12) {
            edge.feed(n as u64, raw).unwrap();
        }
        let tx = tx.take().expect("once");
        tx.send(edge.take(false).unwrap()).unwrap();
        Ok(rx.take())
    };
    let (words, closed) = (Redactions::default(), ClosedKinds::default());
    let a = Archiver::open_based_keeping(&late, PREFIX, &base, words, closed, None, Some(&edge))
        .unwrap();
    assert!(late.edge.borrow().is_none(), "it ended in the open");
    let found = a.shelf.found;
    assert!(found > 9, "the open found minutes of the edge's: {found}");
    let ix = DayIndex::read(&store.get(&key).unwrap().unwrap().bytes).unwrap();
    assert!(ix.bundles.len() > 7);
    for (start, k, _) in &ix.bundles {
        assert!(store.get(k).unwrap().is_some(), "{start} is gone");
    }
}
