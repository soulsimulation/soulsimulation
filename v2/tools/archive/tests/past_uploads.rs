//! Which uploads a world's recorded past needs (`past.rs`): each one a definition ever named, however short a time,
//! and however the archiver comes to the history: from the log's first record, from its closed objects where the log is
//! cut, or from a fork's base.

use std::collections::{BTreeMap, BTreeSet};

use archive::past::PastUploads;
use archive::script::{World, world::pose};
use archive::{Archiver, Base};
use directoryd::directory::store::Memory;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, TransferRec,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope, Version};
use replica::kinds::defined;
use replica::tree::Tree;
use replica::world_model::Audience;
use sim::checkpoint::Checkpoints;
use sim::checkpoint::fork::{Request, fork_with_kinds};

const PREFIX: &str = "worlds/past/";
const SECOND: i64 = 1_000_000;

fn hash(pair: &str) -> String {
    format!("1220{}", pair.repeat(32))
}

fn upload(pair: &str) -> String {
    format!("upload:{}", hash(pair))
}

fn hashes(pairs: &[&str]) -> BTreeSet<String> {
    pairs.iter().map(|p| hash(p)).collect()
}

/// A definition's record whose look is `model`.
fn record(model: &str) -> Value {
    Value::Bytes(format!(r#"{{"looks":{{"model":"{model}"}}}}"#).into_bytes())
}

/// The definition `node` made at `root`, its record naming `model`.
fn defined_as(root: Id, node: Id, model: &str) -> Change {
    Change::Create {
        node,
        kind: Name::new(&defined::kind().0).unwrap(),
        pose: pose(root, None, 0),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, record(model))]),
    }
}

fn effect(sequence: u64, at: i64, node: Id, body: Body) -> Effect {
    Effect {
        envelope: Envelope {
            sequence,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body,
        events: None,
        rest: Default::default(),
    }
}

fn changes(change: Change) -> Body {
    let rest = Default::default();
    Body::Changes(vec![ChangeRec { change, rest }])
}

/// `change`, written by `node` at `at`, applied to `tree`: its part's bytes.
fn part(header: &Header, tree: &mut Tree, at: i64, node: Id, change: Change) -> Vec<u8> {
    let e = effect(tree.next(), at, node, changes(change));
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(vec![e.to_value()])),
    ])))
    .unwrap();
    tree.apply(header, &Part::read(&bytes).unwrap()).unwrap();
    bytes
}

/// An archive that closes an object at each record, so that every one can be read back from the store.
fn small(mut a: Archiver<&Memory>) -> Archiver<&Memory> {
    a.packer.set_target(1);
    a
}

#[test]
fn every_upload_a_definition_ever_named_is_noted_also_from_a_cut_log() {
    let mut w = World::new();
    let node = w.tree.node(w.tree.root()).unwrap();
    let (root, kind) = (node.id(), node.kind().clone());
    let (short, wood, stays) = (w.id(), w.id(), w.id());
    let set = |node, field, to| Change::Set {
        node,
        field,
        to,
        by: None,
    };
    let steps = [
        (root, set(root, 77, Value::Uint(0))),
        // One kind: made, given another look, and gone for good.
        (root, defined_as(root, short, &upload("ab"))),
        (short, set(short, defined::ENTRY, record(&upload("cd")))),
        (short, Change::Remove { node: short }),
        // One whose look is no upload, and one that is still there.
        (root, defined_as(root, wood, "library/oak.glb")),
        (root, defined_as(root, stays, &upload("ef"))),
        (root, set(root, 77, Value::Uint(1))),
    ];
    let mut parts = Vec::new();
    for (n, (node, change)) in steps.into_iter().enumerate() {
        let at = n as i64 * SECOND;
        parts.push(part(&w.header, &mut w.tree, at, node, change));
    }

    let store = Memory::default();
    let open = || small(Archiver::open(&store, PREFIX, &w.header, root, kind.clone()).unwrap());
    let mut a = open();
    let mut seen = Vec::new();
    for (n, raw) in parts.iter().enumerate() {
        a.push(n as u64, raw.clone()).unwrap();
        seen.push(a.past_uploads().unwrap().len());
    }
    assert_eq!(seen, [0, 1, 2, 2, 2, 3, 3]);
    assert_eq!(
        a.real_at(5 * SECOND),
        Some(5 * SECOND),
        "world time is real"
    );
    let all = hashes(&["ab", "cd", "ef"]);
    assert_eq!(a.past_uploads(), Some(&all));
    a.flush().unwrap();
    drop(a);

    // Started again on a log cut after the first kind was gone: only the closed objects still name its looks.
    let mut a = open();
    a.resume_public(5).unwrap();
    assert_eq!(a.past_uploads(), Some(&hashes(&["ab", "cd"])));
    for (n, raw) in parts.iter().enumerate().skip(5) {
        a.push(n as u64, raw.clone()).unwrap();
    }
    assert_eq!(a.past_uploads(), Some(&all));
    drop(a);

    // Fed from the cut alone, it is refused, and never said to be all.
    let mut a = open();
    assert!(a.push(5, parts[5].clone()).is_err());
    assert_eq!(a.past_uploads(), None);
}

#[test]
fn a_fork_s_past_needs_what_its_base_names_and_what_came_after() {
    let dir = std::env::temp_dir().join(format!("past-uploads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut parent = World::new();
    parent.room(1, 1);
    let (root, before) = (parent.header.zone, parent.id());
    let named = defined_as(root, before, &upload("ab"));
    part(&parent.header, &mut parent.tree, 0, root, named);
    let version = Version {
        lineage: parent.header.lineage,
        zone: parent.header.zone,
        epoch: parent.header.epoch,
        sequence: parent.tree.next(),
    };
    let from = dir.join("parent");
    let mut checkpoints = Checkpoints::open(&from, 1, Default::default()).unwrap();
    checkpoints
        .take(&mut parent.tree, version, 0, b"parent-seed")
        .unwrap();
    checkpoints.wait().unwrap();
    let mut fork = fork_with_kinds(
        &from,
        &dir.join("child"),
        Request {
            through: parent.souls[0],
            scope: Scope([0x59; 16]),
            seed: b"child-seed".to_vec(),
            real_us: 59_500_000,
            build: Hash::of(Purpose::Fixture, b"past-uploads").to_bytes(),
            every: 1,
        },
        &parent.header.kinds,
    )
    .unwrap();
    let checkpoint = std::fs::read(dir.join("child/ckpt/ckpt-00000000000000000000")).unwrap();
    let base = Base::read(fork.header.stored(), &checkpoint).unwrap();

    let store = Memory::default();
    let mut a = small(Archiver::open_based(&store, PREFIX, &base).unwrap());
    a.push(0, fork.head.clone()).unwrap();
    assert_eq!(a.past_uploads(), Some(&hashes(&["ab"])));
    // The parent has no clock of its own, as a template: the copy counts its time from the copy, at 59.5 s.
    assert_eq!(a.real_at(0), Some(59_500_000));
    assert_eq!(a.real_at(60 * SECOND), Some(119_500_000));
    let (header, root) = (fork.header.clone(), fork.header.zone);
    let after = fork.minter.mint().unwrap();
    let steps = [
        (before, Change::Remove { node: before }),
        (root, defined_as(root, after, &upload("cd"))),
        (after, Change::Remove { node: after }),
    ];
    for (n, (node, change)) in steps.into_iter().enumerate() {
        let at = (60 + n as i64) * SECOND;
        let raw = part(&header, &mut fork.tree, at, node, change);
        a.push(1 + n as u64, raw).unwrap();
    }
    a.flush().unwrap();
    let both = hashes(&["ab", "cd"]);
    assert_eq!(a.past_uploads(), Some(&both));
    drop(a);
    // Opened again: from the base and the closed objects, before the log's tail is fed.
    let a = Archiver::open_based(&store, PREFIX, &base).unwrap();
    assert_eq!(a.past_uploads(), Some(&both));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_definition_carried_here_from_another_zone_is_noted() {
    let mut w = World::new();
    let (root, node, transfer) = (w.header.zone, w.id(), w.id());
    let carried = vec![ChangeRec {
        change: defined_as(root, node, &upload("ab")),
        rest: Default::default(),
    }];
    let arrive = Body::Transfer(TransferRec::Arrive { transfer, carried });
    let mut past = PastUploads::default();
    past.feed(&[effect(0, 0, root, arrive)]);
    assert_eq!(past.names(), Some(&hashes(&["ab"])));
}
