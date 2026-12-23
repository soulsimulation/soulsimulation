//! #9579: a world's archive on a folder store is the one a bucket holds. The public event index has an object for a day and
//! one for each busy hour of it, whose key continues the day's (`history/everyone/events/<day>` and `<day>/<hour>`).
//! The archiver writes an hour before its day when the hour is full by the time the open day is first published, and
//! after it when it was not yet; on a folder store the second of the two used to be refused, and the archiver of a
//! running world stopped there for good.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use archive::{Archiver, script};
use directoryd::directory::folder::Folder;
use directoryd::directory::store::{Memory, Store, When};
use replica::history::events::{SPLIT, events_key};

const PREFIX: &str = "h/w/";

/// The archive of a scripted world written to `store`: two hours of the first day with enough events for an index of
/// their own, then some of the next day. The open day is published after `published` parts, as a running world does.
fn archived(store: &dyn Store, published: Option<usize>) {
    let queue = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let q = queue.clone();
    let mut w = script::world(
        3,
        10,
        Some(Box::new(move |b: &[u8]| q.borrow_mut().push(b.to_vec()))),
    );
    // Seconds of world time: in each a Soul takes a step and says something, one public event.
    let busy = SPLIT as u64 + 100;
    for t in (0..busy).chain(3_600..3_600 + busy).chain(86_400..86_430) {
        script::tick(&mut w, t * 20, 1, 1);
    }
    let root = w.tree.node(w.tree.root()).expect("the root");
    let (root, kind) = (root.id(), root.kind().clone());
    let mut a = Archiver::open(store, PREFIX, &w.header, root, kind).expect("opens");
    a.packer.set_target(20_000);
    for (n, p) in queue.borrow_mut().drain(..).enumerate() {
        a.push(n as u64, p)
            .unwrap_or_else(|e| panic!("the archiver stopped at part {n}: {e:?}"));
        if published == Some(n) {
            a.publish_open().expect("the open day is published");
            let there = |key: String| {
                store
                    .get(&format!("{PREFIX}{key}"))
                    .expect("reads")
                    .is_some()
            };
            assert!(there(events_key(0, None)), "the day is there");
            assert!(!there(events_key(0, Some(0))), "and its hour is not yet");
        }
    }
    a.flush()
        .unwrap_or_else(|e| panic!("the archiver stopped at its end: {e:?}"));
}

fn held(store: &dyn Store) -> Vec<(String, Vec<u8>)> {
    store
        .list("")
        .expect("lists")
        .into_iter()
        .map(|k| {
            let bytes = store.get(&k).expect("reads").expect("there").bytes;
            (k, bytes)
        })
        .collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("folder-history-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn same(folder: &Folder, bucket: &Memory, what: &str) {
    let (got, want) = (held(folder), held(bucket));
    let keys = |of: &[(String, Vec<u8>)]| of.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&got), keys(&want), "{what}");
    for ((k, a), (_, b)) in got.iter().zip(&want) {
        assert!(a == b, "{what}: {k} differs from the bucket's");
    }
    for key in [
        events_key(0, None),
        events_key(0, Some(0)),
        events_key(0, Some(1)),
    ] {
        let key = format!("{PREFIX}{key}");
        assert!(got.iter().any(|(k, _)| *k == key), "{what}: {key} is there");
    }
}

#[test]
fn i9579_a_worlds_archive_in_a_folder_has_the_buckets_keys_and_bytes() {
    // With no early publishing an hour is written before its day; published after 100 parts (fewer events than an hour
    // needs for an index of its own), the day is there first.
    for (published, first) in [(None, "the hours first"), (Some(100), "the day first")] {
        let dir = scratch("live");
        let (folder, bucket) = (Folder::new(dir.clone()), Memory::default());
        archived(&folder, published);
        archived(&bucket, published);
        same(&folder, &bucket, first);
        // The world started again: its archive is opened on what the store holds and its public index made again.
        archived(&folder, None);
        archived(&bucket, None);
        same(&folder, &bucket, &format!("{first}, started again"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn i9579_a_buckets_archive_copied_into_a_folder_is_the_same_archive() {
    let bucket = Memory::default();
    archived(&bucket, None);
    let dir = scratch("copied");
    let folder = Folder::new(dir.clone());
    for (k, bytes) in held(&bucket) {
        folder
            .put(&k, &bytes, When::Absent)
            .unwrap_or_else(|e| panic!("{k}: {e:?}"));
    }
    same(&folder, &bucket, "copied");
    let _ = std::fs::remove_dir_all(&dir);
}
