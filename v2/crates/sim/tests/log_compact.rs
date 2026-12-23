//! The log's compaction (#3837, `sim::log` rule 9): the bytes before a cut go back to the disk, the offsets and
//! record numbers after it stay, and a crash at any point of the two phases reopens the same records.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use sim::log::compact::{Cut, begin_at, cut_path, prepare, read_cut};
use sim::log::{At, FileStore, Log, look};

const BIG: usize = 64 << 10;

fn payload(i: u64) -> Vec<u8> {
    (0..BIG).map(|k| (i as usize * 31 + k) as u8).collect()
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("log")
}

/// A log of records `..n`, its writer still open, and the place after record `cut`.
fn written(path: &Path, cut: u64, n: u64) -> (Log<FileStore>, At) {
    let (mut log, _) = Log::open(FileStore::open(path).unwrap(), 1).unwrap();
    for i in 0..cut {
        log.append(payload(i)).unwrap();
    }
    log.wait_durable(cut).unwrap();
    let at = log.durable_at();
    for i in cut..n {
        log.append(payload(i)).unwrap();
    }
    log.wait_durable(n).unwrap();
    (log, at)
}

fn reopened(path: &Path) -> (u64, Vec<Vec<u8>>) {
    let (log, found) = Log::open(FileStore::open(path).unwrap(), 1).unwrap();
    drop(log);
    (found.first, found.records)
}

#[test]
fn i3837_a_compacted_log_reopens_from_its_cut_with_the_same_records_and_frees_the_blocks() {
    let path = fresh("i3837-compacted");
    let (mut log, at) = written(&path, 50, 100);
    assert_eq!(at.record, 50);
    let upto = log.durable_at();
    let p = prepare(&path, Cut { at, note: 7 }, upto)
        .unwrap()
        .expect("a copy");
    let durable = log.durable_mark();
    durable.compact(p);
    // The writer finishes it after its next sync, with the record appended meanwhile.
    log.append(payload(100)).unwrap();
    log.wait_durable(101).unwrap();
    // The copy is finished just after that sync returns: wait for its outcome.
    let done = (0..500)
        .find_map(|_| {
            durable.compacted().or_else(|| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                None
            })
        })
        .expect("finished")
        .expect("compacted");
    assert_eq!(done.at, at);
    // Appends go to the compacted file from then on.
    for i in 101..110 {
        log.append(payload(i)).unwrap();
    }
    log.wait_durable(110).unwrap();
    drop(log);
    let meta = std::fs::metadata(&path).unwrap();
    let held = meta.blocks() * 512;
    let dead = at.offset;
    println!(
        "log: {} bytes long, {held} bytes on the disk, {dead} bytes before the cut",
        meta.len()
    );
    assert!(
        held + dead / 2 < meta.len(),
        "the bytes before the cut are a hole"
    );
    assert_eq!(read_cut(&path).unwrap().map(|c| c.note), Some(7));
    let (first, records) = reopened(&path);
    assert_eq!(first, 50);
    assert_eq!(records, (50..110).map(payload).collect::<Vec<_>>());
}

/// #9726: a log another process is writing is looked at as its open would find it, from its cut when it was compacted,
/// and nothing of it is changed, a torn end included. One that is not there is `log-io`, and is not made.
#[test]
fn i9726_a_log_is_looked_at_as_its_open_finds_it_and_is_left_as_it_is() {
    let path = fresh("i9726-look");
    assert_eq!(look(&path).unwrap_err().name, "log-io");
    assert!(!path.exists());
    let (log, at) = written(&path, 30, 60);
    let whole = look(&path).expect("while its writer holds it");
    assert_eq!((whole.first, whole.records.len()), (0, 60));
    let p = prepare(&path, Cut { at, note: 0 }, log.durable_at());
    drop(p.unwrap().unwrap());
    let cut = look(&path).expect("from its cut");
    assert_eq!(cut.first, 30);
    assert_eq!(cut.records, (30..60).map(payload).collect::<Vec<_>>());
    drop(log);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(b"half a record");
    std::fs::write(&path, &bytes).unwrap();
    let torn = look(&path).expect("a torn end is found, not refused");
    assert_eq!(torn.torn.expect("torn").dropped, 13);
    assert_eq!(torn.records, cut.records);
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "left as it is");
    assert!(
        path.with_file_name("log.compact").exists(),
        "and what a compaction left too"
    );
}

#[test]
fn i3837_a_crash_after_the_cut_file_and_before_the_rename_reopens_the_same_records() {
    let path = fresh("i3837-crash-between");
    let (log, at) = written(&path, 30, 60);
    let upto = log.durable_at();
    // Phase one done, phase two never: the process dies with its copy unfinished.
    let p = prepare(&path, Cut { at, note: 0 }, upto).unwrap().unwrap();
    drop(p);
    drop(log);
    assert!(path.with_file_name("log.compact").exists());
    let (first, records) = reopened(&path);
    assert_eq!(first, 30, "read from the cut, in the whole log");
    assert_eq!(records, (30..60).map(payload).collect::<Vec<_>>());
    assert!(
        !path.with_file_name("log.compact").exists(),
        "the unfinished copy is removed at the open"
    );
    // A checkpoint's place before the cut is passed over for the cut; one after it is used.
    let (log, found) =
        Log::open_at(FileStore::open(&path).unwrap(), 1, Some(At::default())).unwrap();
    drop(log);
    assert_eq!(found.first, 30);
}

#[test]
fn i3837_a_cut_that_does_not_check_is_refused_by_name_never_read_from_byte_0() {
    let path = fresh("i3837-cut-bad");
    let (log, at) = written(&path, 10, 20);
    let upto = log.durable_at();
    let wrong = At {
        crc: at.crc ^ 1,
        ..at
    };
    assert_eq!(
        prepare(&path, Cut { at: wrong, note: 0 }, upto)
            .unwrap_err()
            .name,
        "log-cut-bad"
    );
    drop(prepare(&path, Cut { at, note: 0 }, upto).unwrap());
    drop(log);
    let mut bytes = std::fs::read(cut_path(&path)).unwrap();
    bytes[3] ^= 0xff;
    std::fs::write(cut_path(&path), bytes).unwrap();
    let err = Log::open(FileStore::open(&path).unwrap(), 1).err().unwrap();
    assert_eq!(err.name, "log-cut-bad");
}

/// #9916: a log that lost records a checkpoint holds is begun anew at the checkpoint's record. The old one is kept whole
/// with its cut, whatever moment the first try was stopped at, and what is written from then on is read back, from the
/// checkpoint's place too.
#[test]
fn i9916_a_log_begun_at_a_checkpoints_record_keeps_the_old_one_and_takes_what_comes_after() {
    // The checkpoint of record 40 is read on from its own record, or from one before it.
    for (tag, record) in [("at", 40), ("before", 38)] {
        let path = fresh(&format!("i9916-{tag}"));
        let (log, at) = written(&path, 10, 25);
        let cut = Cut { at, note: 7 };
        drop(prepare(&path, cut, log.durable_at()).unwrap());
        drop(log);
        let old = std::fs::read(&path).unwrap();
        let place = At {
            record,
            offset: old.len() as u64 + 5_000,
            crc: 77,
        };
        let kept = path.with_file_name("log.lost-1");
        let begun = || {
            let held = FileStore::open(&path).unwrap();
            let aside = begin_at(&path, 40, Some(place), 1).unwrap();
            drop(held);
            assert_eq!(aside.as_deref(), Some(kept.as_path()));
            assert_eq!(std::fs::read(&kept).unwrap(), old, "whole");
            assert_eq!(read_cut(&kept).unwrap(), Some(cut), "with its cut");
            assert!(!path.with_file_name("log.lost-2").exists());
            let now = read_cut(&path).unwrap().expect("a cut").at;
            assert_eq!(now.record, 40);
            assert_eq!(now == place, record == 40);
            assert!(now.offset > old.len() as u64);
        };
        begun();
        // Stopped after the old log had its second name, then after the new cut was written: the old log still there.
        for new_cut in [false, true] {
            std::fs::remove_file(&path).unwrap();
            std::fs::hard_link(&kept, &path).unwrap();
            if !new_cut {
                std::fs::copy(cut_path(&kept), cut_path(&path)).unwrap();
            }
            let store = FileStore::open(&path).unwrap();
            let (log, found) = Log::open_at(store, 1, Some(place)).unwrap();
            drop(log);
            let short = found.first + (found.records.len() as u64) < 40;
            assert!(short || old.len() < found.end, "found short again");
            begun();
        }
        for n in [0, 3] {
            let store = FileStore::open(&path).unwrap();
            let (mut log, found) = Log::open_at(store, 1, Some(place)).unwrap();
            assert_eq!((found.first, found.records.len()), (40, n));
            for i in n as u64..3 {
                assert_eq!(log.append(payload(i)).unwrap(), 40 + i);
            }
            log.wait_durable(43).unwrap();
        }
        let after: Vec<_> = (0..3).map(payload).collect();
        assert_eq!(reopened(&path), (40, after));
    }
    // One that held nothing is not kept.
    let path = fresh("i9916-empty");
    drop(FileStore::open(&path).unwrap());
    assert_eq!(begin_at(&path, 40, None, 1).unwrap(), None);
    assert!(!path.with_file_name("log.lost-1").exists());
    assert_eq!(reopened(&path), (40, vec![]));
}
