//! Scripted worlds of two days, archived and shipped in memory: a fork's records are numbered as they are, any other
//! world's as parts, with inputs between them.

use super::*;
use archive::{Base, script};
use directoryd::directory::store::Object;
use replica::encode::Name;
use replica::ids::{Id, Version};
use sim::checkpoint::{Blobs, Checkpoints};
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
        self.archived_in(store, 8 << 10);
    }

    /// Archived in objects of about `target` bytes.
    fn archived_in(&self, store: &Kept, target: usize) {
        let history = history(store);
        let mut p = match &self.base {
            Some(base) => Packer::open_based(&history, "", base).unwrap(),
            None => {
                let header = self.header.stored();
                Packer::open(&history, "", header, self.root, self.kind.clone()).unwrap()
            }
        };
        p.set_target(target);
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

/// A remake by run `at`, of a world that stays stopped.
fn again<S: Store>(store: &S, at: u64, piece: impl FnMut(u64) -> R<Option<Piece>>) -> R<String> {
    remade(store, PREFIX, &run(at), || Ok(()), piece)
}

fn run(at: u64) -> Run {
    Run {
        copies: "archive-none-".into(),
        at,
        token: format!("run-{at}"),
        from_copy: None,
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
        let said = again(&store, 1, log.pieces(all)).unwrap();
        assert!(said.starts_with("made again"), "{said}");
        let whole = Compared::Same(ours.len() as u64);
        assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}");
        assert_eq!(
            store.under(&format!("aside/archive-none-1/{PREFIX}")),
            before
        );
        // Once it is the log's, nothing is written.
        let now = store.under("");
        store.left.set(Some(0));
        let said = again(&store, 2, log.pieces(all)).unwrap();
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
        let refused = again(&store, 1, log.pieces(all - 3));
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
            let refused = again(&store, 1, gap);
            assert_eq!(refused.unwrap_err().name, "piece-gap");
            assert_eq!(store.under(""), before);
            again(&store, 1, log.pieces(all)).unwrap();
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
            let done = again(&store, 1, log.pieces(all));
            store.left.set(None);
            if let Err(e) = &done {
                assert_eq!(e.name, "killed", "fork {fork}, after {cut} writes");
                again(&store, 2, log.pieces(all))
                    .unwrap_or_else(|e| panic!("fork {fork}, after {cut} writes: {e}"));
            }
            let whole = Compared::Same(log.numbered().len() as u64);
            assert_eq!(log.compared(&store, all), Ok(whole), "after {cut} writes");
            assert!(
                ["archive-none-1", "archive-none-2"]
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

/// A log that ends before its mark has lost a piece: neither command takes its end for the log's, and nothing is written.
#[test]
fn a_log_that_ends_before_its_mark_is_refused() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 80), life(fork, 50));
        let all = log.records.len();
        for archived in [&log, &other] {
            let store = Kept::default();
            archived.archived(&store);
            let before = store.under("");
            let lost = || {
                let mut whole = log.pieces(all);
                let piece = move |at| if at == 14 { Ok(None) } else { whole(at) };
                to_the_mark(Some(all as u64 - 1), piece)
            };
            let history = history(&store);
            let head = head_of(&history).unwrap().unwrap();
            let refused = compared(&history, &head, lost()).unwrap_err();
            assert_eq!(refused.name, "log-ends-early", "fork {fork}");
            let refused = again(&store, 1, lost()).unwrap_err();
            assert_eq!(refused.name, "log-ends-early", "fork {fork}");
            assert_eq!(store.under(""), before);
            // The whole log goes past its mark, and so does one that was shipped on since the mark was read.
            for mark in [None, Some(3), Some(all as u64 - 1)] {
                again(&store, 1, to_the_mark(mark, log.pieces(all))).unwrap();
            }
        }
    }
}

/// A store that gives no answer to every third request, half of them done all the same.
struct Lossy {
    store: Kept,
    asked: Cell<u32>,
}

impl Lossy {
    fn lossy<T>(&self, f: impl Fn() -> R<T>) -> R<T> {
        let n = self.asked.get();
        self.asked.set(n + 1);
        if n.is_multiple_of(3) {
            if n.is_multiple_of(6) {
                let _ = f();
            }
            return refuse("store-unreachable", "staged");
        }
        f()
    }
}

impl Store for Lossy {
    fn get(&self, key: &str) -> R<Option<Object>> {
        self.lossy(|| self.store.get(key))
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.lossy(|| self.store.put(key, bytes, when))
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.lossy(|| self.store.list(prefix))
    }

    fn delete(&self, key: &str) -> R<()> {
        self.lossy(|| self.store.delete(key))
    }
}

/// A request that gets no answer is made again; a write that was done without one is read back, not refused.
#[test]
fn a_remake_goes_on_over_requests_that_get_no_answer() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let all = log.records.len();
        let store = Kept::default();
        other.archived(&store);
        let before = store.under(PREFIX);
        let lossy = Lossy {
            store,
            asked: Cell::new(0),
        };
        let said = again(&lossy, 1, log.pieces(all)).unwrap();
        assert!(said.starts_with("made again"), "{said}");
        let store = &lossy.store;
        let whole = Compared::Same(log.numbered().len() as u64);
        assert_eq!(log.compared(store, all), Ok(whole), "fork {fork}");
        assert_eq!(
            store.under(&format!("aside/archive-none-1/{PREFIX}")),
            before
        );
        // Another's bytes under the key are no write of this one.
        let taken = Tried(&lossy).put(&format!("{PREFIX}archive/head"), b"x", When::Absent);
        assert_eq!(taken.unwrap_err().name, "precondition-failed");
    }
}

/// A second run takes the mark over while the first still runs, at any of the first's reads after its removal: the first
/// stops, the archive is whole, and no mark is left.
#[test]
fn of_two_remakes_at_once_one_stops() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let all = log.records.len();
        let mut at = 0;
        loop {
            let store = Kept::default();
            other.archived(&store);
            let (mut whole, mut reads, mut second) = (log.pieces(all), 0, false);
            let first = again(&store, 1, |record| {
                if store.under(PREFIX).contains_key(MARK) {
                    if reads == at {
                        second = true;
                        again(&store, 2, log.pieces(all)).unwrap();
                    }
                    reads += 1;
                }
                whole(record)
            });
            if !second {
                break;
            }
            let stopped = first.unwrap_err().name;
            assert!(
                ["archive-remake-other", "precondition-failed"].contains(&stopped),
                "fork {fork}, read {at}: {stopped}"
            );
            let whole = Compared::Same(log.numbered().len() as u64);
            assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}, {at}");
            assert!(!store.under(PREFIX).contains_key(MARK));
            at += 1;
        }
        assert!(at > 10, "{at} reads");
    }
}

/// No head, but objects of an archive or a copy put aside: neither command calls that a world without an archive.
#[test]
fn an_archive_without_its_head_is_named() {
    let log = life(false, 80);
    let all = log.records.len();
    let store = Kept::default();
    let none = |store: &Kept| again(store, 1, log.pieces(all)).map_err(|e| e.name);
    assert!(none(&store).unwrap().starts_with("no archive yet"));
    // Another generation's copy, or another world's, is not this one's.
    for key in [
        "archive-g-1/h/w/l/archive/head",
        "archive-none-1/h/v/l/archive/head",
    ] {
        let key = format!("aside/{key}");
        store.put(&key, b"x", When::Absent).unwrap();
    }
    assert!(none(&store).unwrap().starts_with("no archive yet"));
    let aside = format!("aside/archive-none-1/{PREFIX}archive/head");
    for key in [format!("{PREFIX}archive/obj/1"), aside] {
        store.put(&key, b"x", When::Absent).unwrap();
        let before = store.under("");
        assert_eq!(none(&store), Err("archive-head-missing"), "{key}");
        assert_eq!(store.under(""), before);
        store.delete(&key).unwrap();
    }
}

/// A world that runs after all is told of before anything is taken away.
#[test]
fn a_remake_stops_when_the_world_runs() {
    let (log, other) = (life(false, 50), life(false, 80));
    let store = Kept::default();
    other.archived(&store);
    let before = store.under(PREFIX);
    let runs = || refuse("archive-world-runs", "staged");
    let refused = remade(&store, PREFIX, &run(1), runs, log.pieces(log.records.len()));
    assert_eq!(refused.unwrap_err().name, "archive-world-runs");
    assert_eq!(store.under(PREFIX), before);
}

/// One that is damaged and reached past the log is made again, and the answer says that the copy alone holds the rest.
#[test]
fn a_damaged_archive_that_was_ahead_is_told_of() {
    for fork in [false, true] {
        let log = life(fork, 80);
        let (all, reach) = (log.records.len(), log.numbered().len());
        let store = Kept::default();
        log.archived(&store);
        let object = store.list(&format!("{PREFIX}archive/obj/")).unwrap()[1].clone();
        store.objects.borrow_mut().remove(&object);
        let said = again(&store, 1, log.pieces(all - 3)).unwrap();
        let told = format!(
            "reached {reach}: what is past the log's end, {}, is only",
            reach - 3
        );
        assert!(said.contains(&told), "fork {fork}: {said}");
    }
}

/// An archive that also holds records of an older epoch is refused by name, and left as it is.
#[test]
fn an_archive_of_two_epochs_is_left_alone() {
    let log = life(false, 80);
    let store = Kept::default();
    log.archived(&store);
    let history = history(&store);
    let head = head_of(&history).unwrap().unwrap();
    let list = history.get(&head.newest).unwrap().unwrap();
    let mut manifest = archive::Manifest::read(&list.bytes).unwrap();
    manifest.rows[0].epoch += 1;
    let manifest = manifest.to_bytes().unwrap();
    history
        .put(&head.newest, &manifest, When::Is(&list.etag))
        .unwrap();
    let before = store.under("");
    let refused = again(&store, 1, log.pieces(log.records.len()));
    assert_eq!(refused.unwrap_err().name, "archive-older-epoch");
    assert_eq!(store.under(""), before);
}

/// Objects that each take a while to read, and what was asked of them.
struct Slow {
    objects: BTreeMap<String, Vec<u8>>,
    wait: fn(usize) -> Duration,
    /// How many reads go on now, and the most that did.
    going: Mutex<(usize, usize)>,
    asked: Mutex<Vec<String>>,
}

impl Store for Slow {
    fn get(&self, key: &str) -> R<Option<Object>> {
        let nth = {
            let mut asked = self.asked.lock().unwrap();
            asked.push(key.to_owned());
            asked.len()
        };
        let went = |by: isize| {
            let mut going = self.going.lock().unwrap();
            going.0 = going.0.saturating_add_signed(by);
            going.1 = going.1.max(going.0);
        };
        went(1);
        std::thread::sleep((self.wait)(nth));
        went(-1);
        let bytes = self.objects.get(key).cloned();
        // The first read of this one gets no answer.
        let times = self
            .asked
            .lock()
            .unwrap()
            .iter()
            .filter(|k| *k == key)
            .count();
        if key == "part/00100" && times == 1 {
            return refuse("store-unreachable", "staged");
        }
        Ok(bytes.map(|bytes| Object {
            etag: String::new(),
            bytes,
        }))
    }

    fn put(&self, key: &str, _: &[u8], _: When) -> R<String> {
        refuse("store-error", key)
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        let keys = self.objects.keys().filter(|k| k.starts_with(prefix));
        Ok(keys.cloned().collect())
    }
}

fn slow(pieces: usize, wait: fn(usize) -> Duration) -> Slow {
    let object = |n: usize| (format!("part/{n:05}"), n.to_be_bytes().to_vec());
    Slow {
        objects: (0..pieces).map(object).collect(),
        wait,
        going: Mutex::default(),
        asked: Mutex::default(),
    }
}

/// The pieces are read several at once, each one time, and given as they are; one that gave no answer ahead is asked for
/// again, and a key that was not there at the start is asked for by itself.
#[test]
fn the_logs_pieces_are_read_ahead() {
    let mut store = slow(200, |_| Duration::from_millis(3));
    let ahead = Ahead::over(&store, "part/").unwrap();
    for n in 0..200usize {
        let got = ahead.get(&format!("part/{n:05}")).unwrap().unwrap();
        assert_eq!(got.bytes, n.to_be_bytes());
    }
    assert_eq!(ahead.get("part/00200"), Ok(None));
    let most = store.going.lock().unwrap().1;
    assert!((2..=AT_ONCE).contains(&most), "{most} at once");
    let mut asked = std::mem::take(&mut *store.asked.lock().unwrap());
    asked.sort();
    let mut once: Vec<String> = store.objects.keys().cloned().collect();
    once.insert(100, "part/00100".into());
    once.push("part/00200".into());
    assert_eq!(asked, once);
    // One that goes after the list was read is not made up.
    let ahead = Ahead::over(&store, "part/").unwrap();
    let keys = ahead.keys.clone();
    store.objects.remove("part/00003");
    let ahead = Ahead {
        store: &store,
        keys,
        held: RefCell::default(),
        most: HELD_BYTES,
        said: Cell::new(clock()),
    };
    assert!(ahead.get("part/00002").unwrap().is_some());
    assert_eq!(ahead.get("part/00003"), Ok(None));
    // It only fetches.
    let written = ahead.put("part/00004", b"x", When::Absent);
    assert_eq!(written.map_err(|e| e.name), Err("read-only"));
}

/// The piece asked for right now gets no answer: that is said, never that it is not there, and it is asked for again,
/// with those behind it held meanwhile. As the commands ask, a refusal of that kind is tried again at once.
#[test]
fn a_piece_that_gives_no_answer_when_it_is_asked_for_is_not_missing() {
    let asks = |store: &Slow, key: &str| {
        let asked = store.asked.lock().unwrap();
        asked.iter().filter(|k| *k == key).count()
    };
    let store = slow(200, |_| Duration::ZERO);
    let ahead = Ahead::over(&store, "part/").unwrap();
    let none = ahead.get("part/00100");
    assert_eq!(none.map_err(|e| e.name), Err("store-unreachable"));
    let bytes = |got: R<Option<Object>>| got.unwrap().map(|o| o.bytes);
    for n in 100..120usize {
        let key = format!("part/{n:05}");
        assert_eq!(bytes(ahead.get(&key)), Some(n.to_be_bytes().to_vec()));
        assert_eq!(asks(&store, &key), if n == 100 { 2 } else { 1 }, "{key}");
    }
    let store = slow(200, |_| Duration::ZERO);
    let ahead = Ahead::over(Tried(&store), "part/").unwrap();
    let got = bytes(ahead.get("part/00100"));
    assert_eq!(got, Some(100usize.to_be_bytes().to_vec()));
    assert_eq!(asks(&store, "part/00100"), 2);
}

/// Large pieces: once enough bytes are held no further read begins, and each piece is still read once (one gives no
/// answer at first, and is not asked for here).
#[test]
fn reading_ahead_stops_at_its_bytes() {
    let store = slow(200, |_| Duration::from_millis(3));
    let mut ahead = Ahead::over(&store, "part/").unwrap();
    // Five of these pieces.
    ahead.most = 5 * size_of::<usize>();
    let mut before = 0;
    for n in (0..200usize).filter(|n| *n != 100) {
        let got = ahead.get(&format!("part/{n:05}")).unwrap().unwrap();
        assert_eq!(got.bytes, n.to_be_bytes());
        let asked = store.asked.lock().unwrap().len();
        assert!(
            asked - before <= 5 + AT_ONCE,
            "{} at piece {n}",
            asked - before
        );
        before = asked;
        assert!(ahead.held.borrow().len() < 5 + AT_ONCE);
    }
    assert!((199..=201).contains(&before), "{before} reads");
}

/// A store that runs `then` before the first run's `nth` delete is done, after the run has looked at its mark.
struct Barged<'a> {
    store: &'a Kept,
    left: Cell<u32>,
    then: &'a dyn Fn(),
}

impl Store for Barged<'_> {
    fn get(&self, key: &str) -> R<Option<Object>> {
        self.store.get(key)
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.store.put(key, bytes, when)
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.store.list(prefix)
    }

    fn delete(&self, key: &str) -> R<()> {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        if left == 1 {
            (self.then)();
        }
        self.store.delete(key)
    }
}

/// A whole second run falls between the first's look at its mark and the removal after it, at each of its removals: the
/// first stops there. What its one removal took of the new archive is told by name and made again, by the copy put aside
/// when it was the head or the base, and that copy is whole.
#[test]
fn a_second_remake_at_any_removal_of_the_first_leaves_nothing_lost() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let all = log.records.len();
        let whole = Compared::Same(log.numbered().len() as u64);
        let (mut nth, mut heads, mut objects) = (1, 0, 0);
        loop {
            let at = format!("fork {fork}, removal {nth}");
            let store = Kept::default();
            // In objects as large as the remake's, so that the first day's is the same in both.
            other.archived_in(&store, 1 << 20);
            let before = store.under(PREFIX);
            let second = || {
                again(&store, 2, log.pieces(all)).unwrap();
            };
            let barged = Barged {
                store: &store,
                left: Cell::new(nth),
                then: &second,
            };
            let first = again(&barged, 1, log.pieces(all));
            if barged.left.get() > 0 {
                assert!(first.is_ok(), "{at}: no such removal");
                break;
            }
            let kept = store.under(&format!("aside/archive-none-1/{PREFIX}"));
            assert_eq!(kept, before, "{at}");
            assert!(!store.under(PREFIX).contains_key(MARK), "{at}");
            match again(&store, 3, log.pieces(all)) {
                Ok(said) if said.starts_with("made again") => objects += 1,
                Ok(_) => {}
                Err(e) => {
                    assert_eq!(e.name, "archive-head-missing", "{at}");
                    assert!(e.detail.contains("archive-none-1"), "{at}: {}", e.detail);
                    heads += 1;
                    let mut by_copy = run(4);
                    by_copy.from_copy = Some("archive-none-1".into());
                    remade(&store, PREFIX, &by_copy, || Ok(()), log.pieces(all)).unwrap();
                }
            }
            assert_eq!(log.compared(&store, all).as_ref(), Ok(&whole), "{at}");
            nth += 1;
        }
        assert!(
            heads > 0 && objects > 0,
            "fork {fork}: {heads} heads, {objects} objects"
        );
    }
}

/// By a copy put aside, an archive without its head is made again; what is left of it is copied too. With its head, or
/// by a copy that is not there or not this generation's, nothing is done.
#[test]
fn an_archive_without_its_head_is_made_again_by_a_copy() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let all = log.records.len();
        let store = Kept::default();
        other.archived(&store);
        again(&store, 1, log.pieces(all)).unwrap();
        let by = |label: &str| {
            let mut run = run(5);
            run.from_copy = Some(label.into());
            remade(&store, PREFIX, &run, || Ok(()), log.pieces(all)).map_err(|e| e.name)
        };
        assert_eq!(by("archive-none-1"), Err("usage"), "it has a head");
        store.delete(&format!("{PREFIX}archive/head")).unwrap();
        let left = store.under(PREFIX);
        let before = store.under("");
        assert_eq!(by("archive-none-7"), Err("archive-missing"));
        assert_eq!(by("archive-g-1"), Err("usage"));
        assert_eq!(store.under(""), before);
        assert!(by("archive-none-1").unwrap().starts_with("made again"));
        let whole = Compared::Same(log.numbered().len() as u64);
        assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}");
        let kept = store.under(&format!("aside/archive-none-5/{PREFIX}"));
        assert_eq!(kept, left, "fork {fork}");
        assert!(!store.under(PREFIX).contains_key(MARK));
    }
}

/// A remake was cut off before its first removal, and then the world ran and archived more than was shipped: the next
/// run takes nothing of that away.
#[test]
fn a_mark_is_not_taken_over_when_the_archive_is_ahead_by_then() {
    for fork in [false, true] {
        let (log, other) = (life(fork, 80), life(fork, 50));
        let all = log.records.len();
        let mut cut = 0;
        let store = loop {
            let store = Kept::default();
            other.archived(&store);
            store.left.set(Some(cut));
            let done = again(&store, 1, log.pieces(all));
            assert_eq!(done.unwrap_err().name, "killed");
            store.left.set(None);
            if store.under(PREFIX).contains_key(MARK) {
                break store;
            }
            cut += 1;
        };
        for key in store.list(&format!("{PREFIX}archive/")).unwrap() {
            store.delete(&key).unwrap();
        }
        log.archived(&store);
        let before = store.under("");
        let refused = again(&store, 2, log.pieces(all - 3)).unwrap_err();
        assert_eq!(refused.name, "archive-ahead", "fork {fork}");
        assert_eq!(store.under(""), before);
        // Once the rest is shipped, it is finished.
        again(&store, 2, log.pieces(all)).unwrap();
        let whole = Compared::Same(log.numbered().len() as u64);
        assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}");
        assert!(!store.under(PREFIX).contains_key(MARK));
    }
}

/// The log's lock tells a running world; a folder without a log is told of, never passed over.
#[test]
fn a_remake_holds_the_logs_lock() {
    let dir = std::env::temp_dir().join(format!("ops-archive-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let name = |r: R<File>| r.map(|_| ()).map_err(|e| e.name);
    assert_eq!(name(held_log(&dir)), Err("log-missing"));
    std::fs::write(dir.join("log"), b"x").unwrap();
    let held = held_log(&dir).unwrap();
    assert_eq!(name(held_log(&dir)), Err("log-locked"));
    held.unlock().unwrap();
    assert_eq!(name(held_log(&dir)), Ok(()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An archive without its head, or a fork's without its base: the plain remake names the copy, and the one by that copy,
/// cut off after each of its writes, is finished by a plain one once its mark is there, else by the same again. What was
/// left of the damaged archive is under its own label, and both copies are named.
#[test]
fn a_remake_by_a_copy_cut_off_anywhere_is_finished() {
    for (fork, lost) in [
        (false, "archive/head"),
        (true, "archive/head"),
        (true, "archive/base/"),
    ] {
        let (log, other) = (life(fork, 50), life(fork, 80));
        let all = log.records.len();
        let whole = Compared::Same(log.numbered().len() as u64);
        let mut cut = 0;
        let mut plain = 0;
        loop {
            let at = format!("fork {fork}, no {lost}, after {cut} writes");
            let store = Kept::default();
            other.archived(&store);
            again(&store, 1, log.pieces(all)).unwrap();
            let gone = store.list(&format!("{PREFIX}{lost}")).unwrap();
            assert_eq!(gone.len(), 1, "{at}");
            store.delete(&gone[0]).unwrap();
            let left = store.under(PREFIX);
            let refused = again(&store, 2, log.pieces(all)).unwrap_err();
            assert_eq!(refused.name, "archive-head-missing", "{at}");
            assert!(refused.detail.contains("archive-none-1"), "{at}");
            assert_eq!(store.under(PREFIX), left, "{at}");
            let by_copy = |seconds: u64| {
                let mut run = run(seconds);
                run.from_copy = Some("archive-none-1".into());
                remade(&store, PREFIX, &run, || Ok(()), log.pieces(all))
            };
            store.left.set(Some(cut));
            let done = by_copy(3);
            store.left.set(None);
            let cut_off = done.is_err();
            let (said, taken) = match done {
                Ok(said) => (said, 3),
                Err(e) => {
                    assert_eq!(e.name, "killed", "{at}");
                    if store.under(PREFIX).contains_key(MARK) {
                        plain += 1;
                        (again(&store, 4, log.pieces(all)).unwrap(), 3)
                    } else {
                        (by_copy(5).unwrap(), 5)
                    }
                }
            };
            for named in [
                &format!("aside/archive-none-{taken}/"),
                "aside/archive-none-1/",
            ] {
                assert!(said.contains(named), "{at}: {said}");
            }
            assert_eq!(log.compared(&store, all).as_ref(), Ok(&whole), "{at}");
            let kept = store.under(&format!("aside/archive-none-{taken}/{PREFIX}"));
            assert_eq!(kept, left, "{at}");
            assert!(!store.under(PREFIX).contains_key(MARK), "{at}");
            if !cut_off {
                break;
            }
            cut += 1;
        }
        assert!(plain > 3, "a plain remake finished {plain} of {cut}");
    }
}

/// What is left of an archive without its head may reach past the log's end, and nothing else holds that: the last line
/// says how far it reaches, and where it is.
#[test]
fn what_is_left_past_the_logs_end_is_told_of() {
    for fork in [false, true] {
        let log = life(fork, 80);
        let all = log.records.len();
        let store = Kept::default();
        log.archived(&store);
        let head = store
            .get(&format!("{PREFIX}archive/head"))
            .unwrap()
            .unwrap();
        for (key, bytes) in store.under(PREFIX) {
            let copy = format!("aside/archive-none-1/{PREFIX}{key}");
            store.put(&copy, &bytes, When::Absent).unwrap();
        }
        store.delete(&format!("{PREFIX}archive/head")).unwrap();
        let mut run = run(2);
        run.from_copy = Some("archive-none-1".into());
        let said = remade(&store, PREFIX, &run, || Ok(()), log.pieces(all - 3)).unwrap();
        let reach = log.numbered().len();
        let there =
            format!("aside/archive-none-2/ and reached {reach}: what is past the log's end");
        assert!(said.contains(&there), "fork {fork}: {said}");
        let new = store
            .get(&format!("{PREFIX}archive/head"))
            .unwrap()
            .unwrap();
        let (old, new) = (
            Head::read(&head.bytes).unwrap(),
            Head::read(&new.bytes).unwrap(),
        );
        assert_eq!(
            (old.root, old.kind, old.base),
            (new.root, new.kind, new.base)
        );
    }
}

/// Of an archive that is gone as a whole nothing is put aside, and the last line says so.
#[test]
fn a_remake_by_a_copy_with_nothing_left_says_so() {
    for fork in [false, true] {
        let log = life(fork, 80);
        let all = log.records.len();
        let store = Kept::default();
        life(fork, 50).archived(&store);
        again(&store, 1, log.pieces(all)).unwrap();
        for key in store.list(&format!("{PREFIX}archive/")).unwrap() {
            store.delete(&key).unwrap();
        }
        let mut run = run(2);
        run.from_copy = Some("archive-none-1".into());
        let said = remade(&store, PREFIX, &run, || Ok(()), log.pieces(all)).unwrap();
        assert!(
            said.contains("nothing was left of the one before") && !said.contains("archive-none-2"),
            "{said}"
        );
        assert!(said.contains("aside/archive-none-1/"), "{said}");
        let whole = Compared::Same(log.numbered().len() as u64);
        assert_eq!(log.compared(&store, all), Ok(whole), "fork {fork}");
    }
}

/// A copy's label is this generation's and a number, and a fork's base has the log's header: else nothing is done.
#[test]
fn a_copy_of_something_else_is_refused_before_anything_is_taken_away() {
    assert!(is_copy("archive-none-17", "archive-none-"));
    for other in [
        "archive-none-",
        "archive-none-1-17",
        "archive-g-17",
        "none-17",
    ] {
        assert!(!is_copy(other, "archive-none-"), "{other}");
    }
    let log = life(true, 50);
    let all = log.records.len();
    let store = Kept::default();
    life(true, 80).archived(&store);
    again(&store, 1, log.pieces(all)).unwrap();
    store.delete(&format!("{PREFIX}archive/head")).unwrap();
    let before = store.under("");
    let mut run = run(2);
    run.from_copy = Some("archive-none-1".into());
    let mut pieces = log.pieces(all);
    let other_header = |at: u64| {
        let piece = pieces(at)?;
        Ok(piece.map(|mut p| {
            p.header.push(0);
            p
        }))
    };
    let refused = remade(&store, PREFIX, &run, || Ok(()), other_header).unwrap_err();
    assert_eq!(refused.name, "archive-base-mismatch");
    assert_eq!(store.under(""), before);
}
