//! Scripted worlds of two days, archived and shipped in memory: a fork's records are numbered as they are, any other
//! world's as parts, with inputs between them.

use super::*;
use archive::{Base, script};
use directoryd::directory::store::Object;
use replica::encode::Name;
use replica::ids::{Id, Version};
use sim::checkpoint::{Blobs, Checkpoints};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

const PREFIX: &str = "h/w/l/";

#[derive(Default)]
struct Kept {
    objects: RefCell<BTreeMap<String, Vec<u8>>>,
    /// How many writes and deletes are still done; the one after them is refused, as for a process killed there.
    left: Cell<Option<u32>>,
}

impl Kept {
    fn writes(&self) -> R<()> {
        match self.left.get() {
            Some(0) => refuse("killed", "staged"),
            Some(n) => {
                self.left.set(Some(n - 1));
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn under(&self, prefix: &str) -> BTreeMap<String, Vec<u8>> {
        let all = self.objects.borrow();
        all.iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(prefix)?.to_owned(), v.clone())))
            .collect()
    }
}

fn etag(bytes: &[u8]) -> String {
    to_hex(&replica::ids::sha256(bytes))
}

impl Store for Kept {
    fn get(&self, key: &str) -> R<Option<Object>> {
        let bytes = self.objects.borrow().get(key).cloned();
        Ok(bytes.map(|bytes| Object {
            etag: etag(&bytes),
            bytes,
        }))
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.writes()?;
        let there = self.get(key)?.map(|o| o.etag);
        let holds = match when {
            When::Absent => there.is_none(),
            When::Is(tag) => there.as_deref() == Some(tag),
        };
        if !holds {
            return refuse("precondition-failed", key);
        }
        self.objects
            .borrow_mut()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(etag(bytes))
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        let all = self.objects.borrow();
        Ok(all
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect())
    }

    fn delete(&self, key: &str) -> R<()> {
        self.writes()?;
        self.objects.borrow_mut().remove(key);
        Ok(())
    }
}

/// One life of the scripted world: its log, and what its archive goes by.
struct Life {
    header: Header,
    root: Id,
    kind: Name,
    base: Option<Base>,
    records: Vec<Vec<u8>>,
}

/// An input record (`sim::recorder::is_input`): not a part.
fn input(k: u8) -> Vec<u8> {
    let mark = sim::recorder::MARK.as_bytes();
    let mut b = vec![0xa2, 0x00, 0x60 | mark.len() as u8];
    b.extend_from_slice(mark);
    b.push(k);
    b
}

/// Two lives are the same for their first `alike` ticks.
fn life(fork: bool, alike: u64) -> Life {
    let made = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
    let logged = Rc::clone(&made);
    let mut w = script::world(
        1,
        2,
        Some(Box::new(move |b: &[u8]| {
            logged.borrow_mut().push(b.to_vec())
        })),
    );
    let base = fork.then(|| {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ops-archive-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut kept = Checkpoints::open(&dir, 1 << 20, Blobs::default()).unwrap();
        let version = Version {
            lineage: w.header.lineage,
            zone: w.header.zone,
            epoch: w.header.epoch,
            sequence: w.tree.next(),
        };
        kept.take(&mut w.tree, version, 0, b"a fork").unwrap();
        kept.wait().unwrap();
        made.borrow_mut().clear();
        let bytes = std::fs::read(dir.join("ckpt-00000000000000000000")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        Base::read(w.header.stored(), &bytes).unwrap()
    });
    let day = 86_400_000_000 / script::TICK as u64;
    for t in 0..80u64 {
        let at = if t < 40 { t * 60 } else { day + t * 60 };
        script::tick(&mut w, at, if t < alike { 2 } else { 3 }, 0);
    }
    let mut records = made.borrow().clone();
    if !fork {
        for (k, at) in [5, 30, 60].into_iter().enumerate() {
            records.insert(at, input(k as u8));
        }
    }
    let node = w.tree.node(w.tree.root()).unwrap();
    Life {
        root: node.id(),
        kind: node.kind().clone(),
        header: w.header.clone(),
        base,
        records,
    }
}

impl Life {
    /// Its archive's records, in the order of their numbers.
    fn numbered(&self) -> Vec<&Vec<u8>> {
        let part = |r: &&Vec<u8>| self.base.is_some() || !sim::recorder::is_input(r);
        self.records.iter().filter(part).collect()
    }

    /// Archived as its world does, in small objects.
    fn archived(&self, store: &Kept) {
        let history = history(store);
        let mut p = match &self.base {
            Some(base) => Packer::open_based(&history, "", base).unwrap(),
            None => {
                let header = self.header.stored();
                Packer::open(&history, "", header, self.root, self.kind.clone()).unwrap()
            }
        };
        p.set_target(8 << 10);
        for (n, r) in self.numbered().into_iter().enumerate() {
            p.push(n as u64, r.clone()).unwrap();
        }
        p.flush().unwrap();
    }

    /// Its first `most` records as shipped, seven to a piece.
    fn pieces(&self, most: usize) -> impl FnMut(u64) -> R<Option<Piece>> + '_ {
        let all = &self.records[..most];
        move |at: u64| {
            let rest = &all[(at as usize).min(all.len())..];
            Ok((!rest.is_empty()).then(|| Piece {
                header: self.header.stored().to_vec(),
                first: at,
                records: rest[..rest.len().min(7)].to_vec(),
            }))
        }
    }

    fn compared(&self, store: &Kept, most: usize) -> R<Compared> {
        let history = history(store);
        let head = head_of(&history)?.expect("an archive");
        compared(&history, &head, self.pieces(most))
    }
}

fn history(store: &Kept) -> Under<&Kept> {
    Under {
        store,
        prefix: PREFIX.into(),
    }
}

/// The archive of another life, as a world has it that was brought back without its last records: the first record that
/// is not the log's is named, the archive is made again from the log, and the one before is kept whole.
#[test]
fn an_archive_of_another_life_is_set_aside_and_made_again() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let store = Kept::default();
        other.archived(&store);
        let before = store.under(PREFIX);
        assert!(before.len() > 4, "several objects: {}", before.len());
        let (ours, theirs) = (log.numbered(), other.numbered());
        let first = ours.iter().zip(&theirs).position(|(a, b)| a != b).unwrap();
        let all = log.records.len();
        match log.compared(&store, all).unwrap() {
            Compared::Differs { number, record, .. } => {
                assert_eq!(number, first as u64, "fork {fork}");
                assert_eq!(&log.records[record as usize], ours[first], "fork {fork}");
            }
            found => panic!("fork {fork}: {found:?}"),
        }
        let said = remade(&store, PREFIX, "archive-1", log.pieces(all)).unwrap();
        assert!(said.starts_with("made again"), "{said}");
        let whole = Compared::Same(ours.len() as u64);
        assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}");
        assert_eq!(store.under(&format!("aside/archive-1/{PREFIX}")), before);
        // Once it is the log's, nothing is written.
        let now = store.under("");
        store.left.set(Some(0));
        let said = remade(&store, PREFIX, "archive-2", log.pieces(all)).unwrap();
        assert!(said.starts_with("nothing changed"), "{said}");
        assert_eq!(store.under(""), now);
    }
}

/// An archive ahead of the shipped log holds what nothing else does: it is told of and left alone. One that is behind,
/// as a running world's is, is the log's.
#[test]
fn an_archive_ahead_of_the_log_is_left_alone() {
    for fork in [false, true] {
        let log = life(fork, 80);
        let store = Kept::default();
        log.archived(&store);
        let (all, reach) = (log.records.len(), log.numbered().len() as u64);
        assert_eq!(log.compared(&store, all), Ok(Compared::Same(reach)));
        let short = Compared::Ahead {
            reach,
            end: reach - 3,
        };
        assert_eq!(log.compared(&store, all - 3), Ok(short));
        let before = store.under("");
        let refused = remade(&store, PREFIX, "archive-1", log.pieces(all - 3));
        assert_eq!(refused.unwrap_err().name, "archive-ahead");
        assert_eq!(store.under(""), before);
        // The log goes on after the archive's last object.
        let mut longer = life(fork, 80);
        let last = longer.records.last().unwrap().clone();
        longer.records.push(last);
        assert_eq!(
            longer.compared(&store, all + 1),
            Ok(Compared::Same(reach)),
            "fork {fork}"
        );
    }
}

/// A missing and a damaged object are mended the same way; a log that is not whole takes nothing away.
#[test]
fn a_damaged_archive_is_made_again_only_from_a_whole_log() {
    for fork in [false, true] {
        let log = life(fork, 80);
        let all = log.records.len();
        for damaged in [false, true] {
            let store = Kept::default();
            log.archived(&store);
            let object = store.list(&format!("{PREFIX}archive/obj/")).unwrap()[1].clone();
            store.objects.borrow_mut().remove(&object);
            if damaged {
                store.objects.borrow_mut().insert(object, vec![1, 2, 3]);
            }
            let before = store.under("");
            let gap = |at: u64| {
                let whole = log.pieces(all)(at)?;
                if at >= 70 {
                    return refuse("piece-gap", "staged");
                }
                Ok(whole)
            };
            let refused = remade(&store, PREFIX, "archive-1", gap);
            assert_eq!(refused.unwrap_err().name, "piece-gap");
            assert_eq!(store.under(""), before);
            remade(&store, PREFIX, "archive-1", log.pieces(all)).unwrap();
            let whole = Compared::Same(log.numbered().len() as u64);
            assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}");
        }
    }
}

/// Killed before any of its writes, a remake is finished by the next: the archive is the log's, the one before is whole
/// under `aside/`, and no mark is left.
#[test]
fn a_remake_cut_off_anywhere_is_finished_by_the_next() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let all = log.records.len();
        let mut cut = 0;
        loop {
            let store = Kept::default();
            other.archived(&store);
            let before = store.under(PREFIX);
            store.left.set(Some(cut));
            let done = remade(&store, PREFIX, "archive-1", log.pieces(all));
            store.left.set(None);
            if let Err(e) = &done {
                assert_eq!(e.name, "killed", "fork {fork}, after {cut} writes");
                remade(&store, PREFIX, "archive-2", log.pieces(all))
                    .unwrap_or_else(|e| panic!("fork {fork}, after {cut} writes: {e}"));
            }
            let whole = Compared::Same(log.numbered().len() as u64);
            assert_eq!(log.compared(&store, all), Ok(whole), "after {cut} writes");
            assert!(
                ["archive-1", "archive-2"]
                    .iter()
                    .any(|l| store.under(&format!("aside/{l}/{PREFIX}")) == before),
                "fork {fork}, after {cut} writes: the one before is whole"
            );
            assert!(!store.under(PREFIX).contains_key(MARK));
            if done.is_ok() {
                break;
            }
            cut += 1;
        }
        assert!(cut > 10, "it was cut off at each of its {cut} writes");
    }
}
