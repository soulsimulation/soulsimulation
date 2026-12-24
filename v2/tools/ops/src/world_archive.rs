//! `ops archive-compare` and `ops archive-remake`: whether a world's archive is its log's, and the remedy when it is not
//! (`archive-source-mismatch`). Runbook: `v2/docs/runbook/world-restarting.md`, "An archive that is not the log's".
//!
//! ```text
//! ops archive-compare <instance> (--dir <world folder> | --generation <label|none>) [--store <store>]
//! ops archive-remake  <instance> (--dir <world folder> | --generation <label|none> --without-lock) [--store <store>]
//!                     [--from-copy <label>]
//! ```
//!
//! A world's log is shipped to the store in pieces, from record 0 on, and its archiver packs the same records into closed
//! objects beside them, each under its number: a fork's by record, any other world's by part (inputs are not parts). An
//! archiver that is sent a record it has with other bytes ends for good, and the log on the disk is never cut again.
//!
//! **Compare** reads each closed object the archive's head reaches, and the shipped pieces from record 0 through the last
//! of them, record by record. It writes nothing (the store refuses a write by this tool: [`ReadOnly`]) and may run while
//! the world does. It ends with 0 when every record is the same; otherwise with 1 and one of these names:
//! `archive-source-mismatch` (the first number that differs), `archive-ahead` (the archive holds more than was shipped),
//! `archive-remake-unfinished`, `archive-head-missing` (no head, but objects or a copy put aside), `archive-older-epoch`,
//! or the archive's own refusal (`archive-hash`, `archive-missing`, ...). Both commands refuse a log that ends before its
//! mark, the last record the world's directory record says is stored (`log-ends-early`).
//!
//! **Remake** is for a world that is stopped. An archive that is the log's it leaves as it is, and one that is ahead of the
//! log it refuses. Any other one it copies to `aside/archive-<generation>-<seconds>/`, reads each copy back, and only then
//! takes it away and packs the shipped records into a new one, which it compares. The copy stays: it may hold records
//! nothing else does. It holds the lock of the log in `--dir`, which a running world has; `--without-lock` says that the
//! operator has made sure otherwise that the world is stopped, as where its folder or log is gone. It also stops if the
//! world's directory record is written meanwhile, but a running world writes that only with a checkpoint, at most once in
//! ten minutes. From before the first removal until the new one is compared the store holds a mark ([`MARK`]) with the run's
//! own token; a run that was cut off is finished by the next, which takes the mark over, unless the archive that is there
//! by then is ahead of the log. One run at a time: one whose mark is no longer its own removes nothing more. An archive
//! without its head or its base and with no mark, as a remake that was disturbed can leave it, is made again by those of a
//! copy put aside: `--from-copy`.
//!
//! The store is `--store`, else `$WORLDD_STORE`, else `$DIRECTORY_STORE_URL`, as `ops world-restore` reads it. The world's
//! store generation has to be said, by its folder (whose `generation` file names it) or by its label: without it the tool
//! would read the archive of an earlier life of the world.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use archive::{Head, Packer, R, Row, Segment, refuse};
use directoryd::directory::store::{Object, Store, When};
use replica::directory::WorldRecord;
use replica::effects::Header;
use replica::encode::to_hex;
use supervisor::bucket::{Bucket, Generation, Under};
use worldd::backup_claim;
use worldd::shipping::{self, Piece};

use crate::world::err;
use crate::world_restore::{ReadOnly, support_world};

/// Beside the archive while it is made again: the label under `aside/` of the copy whose head and base it goes by, that of
/// the copy of the one before, and the run's token.
const MARK: &str = "archive.remake";

struct Asked {
    instance: String,
    /// Where the world's history is in the store.
    prefix: String,
    /// Where the shipped pieces of its log are.
    pieces: String,
    /// What the labels of its archives put aside begin with: its store generation is in them, whose objects lie apart.
    copies: String,
    store: Generation<Bucket>,
    key: String,
    record: WorldRecord,
}

/// How often a request the store did not answer is made again, and the first wait, doubled each time (as `world-aside`).
const RETRIES: u32 = 5;
const FIRST_WAIT: Duration = if cfg!(test) {
    Duration::from_millis(1)
} else {
    Duration::from_secs(2)
};

/// A store whose requests are made again while it is out of reach (`store-unreachable`): these commands make thousands. A
/// write that got no answer may have been done: when the next try finds the key taken, it is read back.
struct Tried<S>(S);

fn tried<T>(what: &str, mut f: impl FnMut() -> R<T>) -> R<T> {
    let mut wait = FIRST_WAIT;
    for _ in 0..RETRIES {
        match f() {
            Err(e) if e.name == "store-unreachable" => {
                let (why, s) = (&e.detail, wait.as_secs());
                eprintln!("store: {what}: out of reach ({why}), trying again in {s} s");
                std::thread::sleep(wait);
                wait *= 2;
            }
            answer => return answer,
        }
    }
    f()
}

impl<S: Store> Store for Tried<S> {
    fn get(&self, key: &str) -> R<Option<Object>> {
        tried(key, || self.0.get(key))
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        let mut lost = false;
        let done = tried(key, || {
            let answer = self.0.put(key, bytes, when);
            lost |= matches!(&answer, Err(e) if e.name == "store-unreachable");
            answer
        });
        match done {
            Err(e) if lost && e.name == "precondition-failed" => match self.get(key)? {
                Some(o) if o.bytes == bytes => Ok(o.etag),
                _ => Err(e),
            },
            answer => answer,
        }
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        tried(prefix, || self.0.list(prefix))
    }

    fn delete(&self, key: &str) -> R<()> {
        tried(key, || self.0.delete(key))
    }
}

const COMPARE: &str = "ops archive-compare <instance> (--dir <world folder> | --generation <label|none>) [--store <store>]";
const REMAKE: &str = "ops archive-remake <instance> (--dir <world folder> | --generation <label|none> --without-lock) \
                      [--store <store>] [--from-copy <label>]: it holds the lock of the log in the world's folder; \
                      --without-lock says that you have made sure otherwise that the world is stopped";

fn arg(args: &[String], name: &str) -> Option<String> {
    let at = args.iter().position(|a| a == name);
    at.and_then(|k| args.get(k + 1)).cloned()
}

fn asked(args: &[String], usage: &str) -> R<Asked> {
    let usage = || err("usage", usage);
    let arg = |name: &str| arg(args, name);
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let instance = args.first().ok_or_else(usage)?;
    let world = supervisor::World::parse(instance).map_err(|e| err("usage", &e))?;
    let label = match (arg("--generation"), arg("--dir")) {
        (Some(label), None) => Some(label).filter(|l| l != "none"),
        (None, Some(dir)) => {
            let dir = Path::new(&dir);
            if !dir.join("world.json").is_file() {
                return refuse("usage", format!("{}: no world's folder", dir.display()));
            }
            // Another world's folder would give another's generation, and another's lock.
            support_world(dir, instance)?;
            supervisor::generation(dir).map_err(|e| err("generation-bad", &e))?
        }
        _ => return Err(usage()),
    };
    let spec = arg("--store")
        .or_else(|| env("WORLDD_STORE"))
        .or_else(|| env("DIRECTORY_STORE_URL"))
        .ok_or_else(usage)?;
    let generation = label.as_deref().unwrap_or("none");
    println!("generation: {generation}");
    let store = Generation::new(
        Bucket::from_spec(&spec)?.for_world(),
        world,
        label.as_deref(),
    );
    let key = WorldRecord::key(&world.lineage, world.zone);
    let Some(record) = Tried(&store).get(&key)? else {
        return refuse("record-missing", key.as_str());
    };
    Ok(Asked {
        instance: instance.clone(),
        prefix: format!("h/{instance}/{}/", to_hex(&world.lineage)),
        pieces: key.replacen("world/", "part/", 1) + "/",
        copies: format!("archive-{generation}-"),
        record: WorldRecord::read(&record.bytes)?,
        key,
        store,
    })
}

/// How many of the log's pieces are read at once, how many are held, and how many bytes of them: a piece may be 8 MiB, and
/// the machine has living worlds beside this. Reads under way when the bytes are reached are still finished.
const AT_ONCE: usize = 16;
const HELD: usize = 64;
const HELD_BYTES: usize = 64 << 20;

/// A store whose objects under one prefix are read ahead: a log has thousands of pieces, in the order of their keys, and
/// one after the other they take a round trip each. What is listed at the start is read [`HELD`] at a time, [`AT_ONCE`] at
/// once, and no more once [`HELD_BYTES`] are held; any other key is asked for by itself, and so is one that gave no answer
/// ahead. It only fetches: a write is refused. Says once a minute how far it is.
struct Ahead<S> {
    store: S,
    keys: Vec<String>,
    held: RefCell<BTreeMap<String, Object>>,
    /// [`HELD_BYTES`]; a test sets it small.
    most: usize,
    said: Cell<Instant>,
}

#[allow(clippy::disallowed_methods)] // Operations: how long a look takes is wall time.
fn clock() -> Instant {
    Instant::now()
}

impl<S: Store + Sync> Ahead<S> {
    fn over(store: S, prefix: &str) -> R<Ahead<S>> {
        Ok(Ahead {
            keys: store.list(prefix)?,
            store,
            held: RefCell::default(),
            most: HELD_BYTES,
            said: Cell::new(clock()),
        })
    }

    /// The object at `keys[at]`; those after it are held.
    fn read_from(&self, at: usize) -> R<Option<Object>> {
        let now = clock();
        if now.duration_since(self.said.get()) >= Duration::from_secs(60) {
            self.said.set(now);
            println!("reading the log: piece {at} of {}", self.keys.len());
        }
        let asked = &self.keys[at];
        let until = self.keys.len().min(at + HELD) - 1;
        let mut held = self.held.borrow_mut();
        held.retain(|k, _| (asked..=&self.keys[until]).contains(&k));
        let keys: Vec<&String> = self.keys[at..=until]
            .iter()
            .filter(|k| !held.contains_key(*k))
            .collect();
        let (store, most, next) = (&self.store, self.most, AtomicUsize::new(0));
        let bytes = AtomicUsize::new(held.values().map(|o| o.bytes.len()).sum());
        // The first is the one asked for: it is read however much is held.
        let more = || next.load(Ordering::Relaxed) == 0 || bytes.load(Ordering::Relaxed) < most;
        let read = Mutex::new(Vec::with_capacity(keys.len()));
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE.min(keys.len()) {
                s.spawn(|| {
                    while more()
                        && let Some(&key) = keys.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        let answer = store.get(key);
                        if let Ok(Some(object)) = &answer {
                            bytes.fetch_add(object.bytes.len(), Ordering::Relaxed);
                        }
                        read.lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push((key, answer));
                    }
                });
            }
        });
        let mut found = None;
        for (key, answer) in read.into_inner().unwrap_or_else(|e| e.into_inner()) {
            if key == asked {
                found = Some(answer);
            } else if let Ok(Some(object)) = answer {
                held.insert(key.clone(), object);
            }
        }
        // Not read is never "not there".
        found.unwrap_or_else(|| self.store.get(asked))
    }
}

impl<S: Store + Sync> Store for Ahead<S> {
    fn get(&self, key: &str) -> R<Option<Object>> {
        let held = self.held.borrow_mut().remove(key);
        match self.keys.binary_search_by(|k| k.as_str().cmp(key)) {
            _ if held.is_some() => Ok(held),
            Ok(at) => self.read_from(at),
            Err(_) => self.store.get(key),
        }
    }

    fn put(&self, key: &str, _: &[u8], _: When) -> R<String> {
        refuse("read-only", format!("a write to {key}"))
    }
}

/// The shipped pieces through the last record that `mark`, the world's record read before them, says is stored. A log that
/// ends before that has lost a piece, and is refused: its end is not the log's.
fn to_the_mark(
    mark: Option<u64>,
    mut piece: impl FnMut(u64) -> R<Option<Piece>>,
) -> impl FnMut(u64) -> R<Option<Piece>> {
    move |at| {
        let found = piece(at)?;
        match mark {
            Some(mark) if found.is_none() && at <= mark => refuse(
                "log-ends-early",
                format!(
                    "no piece at record {at}, and the world's record says that {mark} is stored"
                ),
            ),
            _ => Ok(found),
        }
    }
}

pub fn compare(args: &[String]) -> R<()> {
    let a = asked(args, COMPARE)?;
    let store = ReadOnly(Tried(&a.store));
    let pieces = Ahead::over(&store, &a.pieces)?;
    let piece = to_the_mark(a.record.mark, |at| {
        Ok(shipping::piece_at(&pieces, &a.record, at)?.map(|p| p.1))
    });
    let history = Under {
        store: &store,
        prefix: a.prefix.clone(),
    };
    if history.get(MARK)?.is_some() {
        return refuse(
            "archive-remake-unfinished",
            "a remake of this archive was cut off: run ops archive-remake again",
        );
    }
    let Some(head) = head_of(&history)? else {
        none_begun(&store, &a.prefix, &a.copies)?;
        println!("archive-compare: {}: no archive yet", a.instance);
        return Ok(());
    };
    let reach = same(compared(&history, &head, piece)?)?;
    println!(
        "archive-compare: {}: the archive's {} are the log's",
        a.instance,
        counted(reach, &head)
    );
    Ok(())
}

pub fn remake(args: &[String]) -> R<()> {
    // Before the world's record is read: nothing the world wrote until it stopped is missing from that.
    // Held to the end of the run.
    let lock = match (
        args.iter().any(|a| a == "--without-lock"),
        arg(args, "--dir"),
    ) {
        (true, _) => None,
        (false, Some(dir)) => Some(held_log(Path::new(&dir))?),
        (false, None) => return Err(err("usage", REMAKE)),
    };
    let a = asked(args, REMAKE)?;
    if let (Some(_), Some(dir)) = (&lock, arg(args, "--dir")) {
        last_ran_from(Path::new(&dir), &a.record)?;
    }
    let store = Tried(&a.store);
    let pieces = Ahead::over(&store, &a.pieces)?;
    let piece = to_the_mark(a.record.mark, |at| {
        Ok(shipping::piece_at(&pieces, &a.record, at)?.map(|p| p.1))
    });
    // A world that runs writes its record with each checkpoint, at most once in ten minutes: this finds one only in a
    // remake that takes longer. The lock is what tells a running world.
    let still = || match store.get(&a.key)? {
        Some(now) if WorldRecord::read(&now.bytes)? == a.record => Ok(()),
        _ => refuse(
            "archive-world-runs",
            "the world's record was written meanwhile: stop the world, then run this again. Nothing was taken away",
        ),
    };
    use std::hash::{BuildHasher, Hasher};
    let random = std::hash::RandomState::new().build_hasher().finish();
    let run = Run {
        copies: a.copies.clone(),
        at: (worldd::answers::now() / 1_000_000) as u64,
        token: format!("{random:016x}-{}", std::process::id()),
        from_copy: arg(args, "--from-copy"),
    };
    let done = remade(&a.store, &a.prefix, &run, still, piece)?;
    println!("archive-remake: {}: {done}", a.instance);
    Ok(())
}

/// The lock of the log in the world's folder, as long as the file is kept: a world that runs has it, and one cannot
/// start meanwhile. The lock is on the file, not on its name: a compaction may put another in its place between the two,
/// so it counts only while the path still names the file it is on (as `sim::log::FileStore::open`).
fn held_log(dir: &Path) -> R<File> {
    let path = dir.join("log");
    let io = |e: std::io::Error| err("io", &format!("{}: {e}", path.display()));
    for _ in 0..3 {
        let file = match File::open(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return refuse(
                    "log-missing",
                    format!(
                        "{}: no log there, so no lock to tell a running world by: make sure that it is stopped, and say \
                         so with --without-lock",
                        dir.display()
                    ),
                );
            }
            file => file.map_err(io)?,
        };
        if file.try_lock().is_err() {
            return refuse(
                "log-locked",
                "the world runs, or another remake of its archive does",
            );
        }
        let held = file.metadata().map_err(io)?;
        match std::fs::metadata(&path) {
            Ok(named) if (named.dev(), named.ino()) == (held.dev(), held.ino()) => return Ok(file),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
            _ => {}
        }
    }
    refuse("log-moved", "the log is replaced each time: the world runs")
}

/// The lock in a folder tells of a world that runs from that folder only: the claim in force on the world has to be the
/// last one made from it. A folder that never claimed, as a restored one, cannot be told by that.
fn last_ran_from(dir: &Path, record: &WorldRecord) -> R<()> {
    match (backup_claim::kept(dir), record.current()) {
        (Some(kept), Some(now)) if kept != now.token => refuse(
            backup_claim::TAKEN,
            format!(
                "{}: the world was last claimed from another folder (epoch {}, machine {}): use that one, with the world \
                 stopped there",
                dir.display(),
                now.epoch,
                now.machine.as_str()
            ),
        ),
        (None, Some(now)) => {
            eprintln!(
                "archive-remake: WARNING: {} holds no claim, so nothing here tells whether the world runs elsewhere: it \
                 was last claimed on machine {} (epoch {})",
                dir.display(),
                now.machine.as_str(),
                now.epoch
            );
            Ok(())
        }
        _ => Ok(()),
    }
}

fn counted(n: u64, head: &Head) -> String {
    let what = if head.base.is_some() {
        "records"
    } else {
        "parts"
    };
    format!("{n} closed {what}")
}

fn head_of(history: &impl Store) -> R<Option<Head>> {
    let head = history.get("archive/head")?;
    head.map(|h| Head::read(&h.bytes)).transpose()
}

/// The shipped records in order, each under the number an archive gives it: the record's own for a fork's, the part's for
/// any other world's.
struct Shipped<F> {
    piece: F,
    queue: VecDeque<Vec<u8>>,
    header: Vec<u8>,
    by_record: bool,
    record: u64,
    number: u64,
}

struct Numbered {
    number: u64,
    record: u64,
    bytes: Vec<u8>,
}

impl<F: FnMut(u64) -> R<Option<Piece>>> Shipped<F> {
    fn new(mut piece: F, by_record: bool) -> R<Shipped<F>> {
        let Some(first) = piece(0)? else {
            return refuse("restore-gap", "the store holds no piece at record 0");
        };
        Ok(Shipped {
            piece,
            queue: first.records.into(),
            header: first.header,
            by_record,
            record: 0,
            number: 0,
        })
    }

    fn next(&mut self) -> R<Option<Numbered>> {
        loop {
            if self.queue.is_empty() {
                let Some(p) = (self.piece)(self.record)? else {
                    return Ok(None);
                };
                if p.header != self.header {
                    return refuse("restore-header-differs", "the pieces name two headers");
                }
                self.queue = p.records.into();
            }
            let Some(bytes) = self.queue.pop_front() else {
                return refuse(
                    "restore-gap",
                    format!("an empty piece at record {}", self.record),
                );
            };
            let record = self.record;
            self.record += 1;
            if !self.by_record && sim::recorder::is_input(&bytes) {
                continue;
            }
            let number = self.number;
            self.number += 1;
            return Ok(Some(Numbered {
                number,
                record,
                bytes,
            }));
        }
    }
}

#[derive(Debug, PartialEq)]
enum Compared {
    /// Every closed record is the log's, up to this number.
    Same(u64),
    /// Every shipped one is, but the shipped log ends at `end`, before the archive's `reach`.
    Ahead { reach: u64, end: u64 },
    /// The first that is not the log's.
    Differs {
        number: u64,
        record: u64,
        object: String,
    },
}

/// The closed objects `head` reaches against the shipped records.
fn compared<S: Store>(
    history: &S,
    head: &Head,
    piece: impl FnMut(u64) -> R<Option<Piece>>,
) -> R<Compared> {
    let base = archive::stored_base(history, "", head)?;
    let mut log = Shipped::new(piece, base.is_some())?;
    let rows = archive::closed_rows(history, head)?;
    let epoch = Header::read(&log.header)?.epoch;
    if let Some(r) = rows.iter().find(|r| r.epoch != epoch) {
        return refuse(
            "archive-older-epoch",
            format!(
                "{} is of epoch {}, the log is of {epoch}: this tool knows one epoch",
                r.key, r.epoch
            ),
        );
    }
    let mut next = base.map_or(0, |b| b.record);
    let end = |r: &Row| r.first.saturating_add(r.count);
    let reach = rows.last().map_or(next, end);
    while log.number < next {
        if log.next()?.is_none() {
            let end = log.number;
            return Ok(Compared::Ahead { reach, end });
        }
    }
    for row in rows {
        let object = archive::closed_object(history, &row)?;
        if row.first != next || object.first != next || object.records.len() as u64 != row.count {
            return refuse(
                "archive-gap",
                format!("{}: {} after {next}", row.key, row.first),
            );
        }
        for ours in object.records {
            let Some(theirs) = log.next()? else {
                let end = log.number;
                return Ok(Compared::Ahead { reach, end });
            };
            if ours != theirs.bytes || object.header != log.header {
                return Ok(Compared::Differs {
                    number: theirs.number,
                    record: theirs.record,
                    object: row.key,
                });
            }
            next += 1;
        }
    }
    Ok(Compared::Same(next))
}

/// How far an archive that is the log's reaches; any other is refused.
fn same(found: Compared) -> R<u64> {
    match found {
        Compared::Same(reach) => Ok(reach),
        Compared::Ahead { reach, end } => refuse(
            "archive-ahead",
            format!(
                "the archive's next number is {reach}, but the shipped pieces end at {end}; as far as they go it is the \
                 log's. If the world runs, compare again a minute later. If it is stopped, its last records may not have \
                 been shipped, and only its archive holds them: keep both as they are"
            ),
        ),
        Compared::Differs {
            number,
            record,
            object,
        } => refuse(
            "archive-source-mismatch",
            format!(
                "number {number} (record {record} of the log) is archived with other bytes, in {object}"
            ),
        ),
    }
}

/// One run of the remake: its copy goes to `aside/<copies><at>/`, and its mark carries a `token` no other run has.
struct Run {
    copies: String,
    at: u64,
    token: String,
    /// The label of a copy put aside, for an archive that has lost its head or its base.
    from_copy: Option<String>,
}

/// An archive without its head, or whose head names a base that is not whole, cannot be read, nor made again by itself.
/// Without a head only a world that has not begun one passes: it has nothing of an archive, and no copy put aside.
fn none_begun<S: Store>(store: &S, prefix: &str, copies: &str) -> R<()> {
    let left = store.list(&format!("{prefix}archive/"))?.len();
    let head = format!("/{prefix}archive/head");
    let aside = store.list(&format!("aside/{copies}"))?;
    let of = |k: &String| Some(k.strip_prefix("aside/")?.strip_suffix(&head)?.to_owned());
    let mut labels: Vec<String> = aside.iter().filter_map(of).collect();
    labels.retain(|l| is_copy(l, copies));
    if left == 0 && labels.is_empty() {
        return Ok(());
    }
    refuse(
        "archive-head-missing",
        match labels.is_empty() {
            true => format!(
                "no head, or not its base; {left} objects of it are there, and no copy put aside: keep them"
            ),
            false => format!(
                "no head, or not its base; {left} objects of it are there. Copies put aside: {}. Make it again by one \
                 of them: --from-copy <label>",
                labels.join(", ")
            ),
        },
    )
}

/// Whether `label` is a copy of this generation's archive: `copies` and the seconds, nothing else. Another generation's
/// label may begin with the same.
fn is_copy(label: &str, copies: &str) -> bool {
    let at = label.strip_prefix(copies).unwrap_or_default();
    !at.is_empty() && at.bytes().all(|b| b.is_ascii_digit())
}

/// How far the closed objects under `archive/` reach, by their names and the last one's records: also without a head.
fn objects_reach<S: Store>(history: &S) -> R<Option<u64>> {
    let first = |k: &String| -> Option<u64> {
        let name = k.strip_prefix("archive/obj/")?;
        name.split('-').nth(1)?.parse().ok()
    };
    let keys = history.list("archive/obj/")?;
    let Some(last) = keys.iter().filter_map(first).max() else {
        return Ok(None);
    };
    let mut reach = last;
    for key in keys.iter().filter(|k| first(k) == Some(last)) {
        let object = history.get(key)?.map(|o| Segment::read(&o.bytes));
        if let Some(Ok(object)) = object {
            reach = reach.max(last.saturating_add(object.records.len() as u64));
        }
    }
    Ok(Some(reach))
}

/// The refusals of an archive with an object or a list of it missing or damaged: it can be made again. Its base cannot.
const DAMAGED: [&str; 4] = [
    "archive-missing",
    "archive-hash",
    "archive-crc",
    "archive-gap",
];

/// Everything under `archive/` copied to `aside/<label>/`, each copy read back.
fn put_aside<S: Store>(store: &S, prefix: &str, label: &str) -> R<()> {
    let under = |prefix: String| Under { store, prefix };
    let (history, aside) = (
        under(prefix.to_owned()),
        under(format!("aside/{label}/{prefix}")),
    );
    let (mut objects, mut bytes) = (0, 0);
    for key in history.list("archive/")? {
        let Some(o) = history.get(&key)? else {
            return refuse(
                "archive-changed",
                format!("{key} went; is the world stopped?"),
            );
        };
        if let Err(e) = aside.put(&key, &o.bytes, When::Absent)
            && e.name != "precondition-failed"
        {
            return Err(e);
        }
        if aside.get(&key)?.is_none_or(|c| c.bytes != o.bytes) {
            return refuse(
                "aside-copy-differs",
                format!("the copy of {key} under aside/{label}/; nothing was taken away"),
            );
        }
        (objects, bytes) = (objects + 1, bytes + o.bytes.len());
    }
    println!("copied to aside/{label}/ and read back: {objects} objects, {bytes} bytes");
    Ok(())
}

/// The world's archive under `prefix` made again from the shipped records if it is not theirs, the one before copied to
/// `aside/` (see the module); `still` refuses once the world runs. What was done.
fn remade<S: Store>(
    store: &S,
    prefix: &str,
    run: &Run,
    still: impl Fn() -> R<()>,
    mut piece: impl FnMut(u64) -> R<Option<Piece>>,
) -> R<String> {
    let patient = &Tried(store);
    let under = |prefix: String| Under {
        store: patient,
        prefix,
    };
    let history = under(prefix.to_owned());
    let fresh = format!("{}{}", run.copies, run.at);
    let mark = history.get(MARK)?;
    let live = history.get("archive/head")?;
    // Whether its own head and base can be gone by.
    let able = match &live {
        None => false,
        Some(live) => match archive::stored_base(&history, "", &Head::read(&live.bytes)?) {
            Ok(_) => true,
            Err(e) if e.name == "archive-missing" || e.name == "archive-base-hash" => false,
            Err(e) => return Err(e),
        },
    };
    // The mark: the label of the copy whose head and base it goes by, that of the copy of what it takes away (the same
    // one but with `--from-copy`), and the token of the run that goes on with it.
    let (label, taken) = match (&mark, &run.from_copy) {
        (Some(m), _) => {
            let text = std::str::from_utf8(&m.bytes).unwrap_or_default();
            match text.split(' ').collect::<Vec<_>>()[..] {
                [label, taken, _] => (label.to_owned(), taken.to_owned()),
                _ => return refuse("archive-bad", "the remake's mark names no labels"),
            }
        }
        (None, Some(copy)) if able || !is_copy(copy, &run.copies) => {
            return refuse(
                "usage",
                format!(
                    "--from-copy {copy}: only for an archive without its head or its base, and a copy {}<seconds>",
                    run.copies
                ),
            );
        }
        (None, Some(copy)) => (copy.clone(), fresh.clone()),
        (None, None) => (fresh.clone(), fresh.clone()),
    };
    let aside = under(format!("aside/{label}/{prefix}"));
    if let Some(live) = &live {
        let head = Head::read(&live.bytes)?;
        match compared(&history, &head, &mut piece) {
            // A run that was cut off may have packed some of it: only a whole remake takes its mark away.
            Ok(Compared::Same(reach)) if mark.is_none() => {
                return Ok(format!(
                    "nothing changed: the archive's {} are the log's",
                    counted(reach, &head)
                ));
            }
            // Also under a mark: the world may have run since that run was cut off.
            Ok(ahead @ Compared::Ahead { .. }) => {
                same(ahead)?;
            }
            Ok(_) => {}
            Err(e) if DAMAGED.contains(&e.name) || (!able && e.name == "archive-base-hash") => {}
            Err(e) => return Err(e),
        }
    }
    if mark.is_none() && !able && run.from_copy.is_none() {
        none_begun(patient, prefix, &run.copies)?;
        return Ok("no archive yet: the world's next start begins one".into());
    }
    // What the new archive goes by: its own head and base, or the copy's.
    let by = if mark.is_none() && able {
        &history
    } else {
        &aside
    };
    let Some(head) = head_of(by)? else {
        return refuse("archive-missing", format!("aside/{label}/ holds no head"));
    };
    let base = archive::stored_base(by, "", &head)?;
    // Every piece is read once before anything is taken away.
    let mut log = Shipped::new(&mut piece, true)?;
    while log.next()?.is_some() {}
    if base.as_ref().is_some_and(|b| b.header != log.header) {
        return refuse(
            "archive-base-mismatch",
            "the base's header is not the log's: nothing was taken away",
        );
    }
    if mark.is_none() {
        put_aside(patient, prefix, &fresh)?;
        let now = history.get("archive/head")?;
        if now.map(|h| h.etag) != live.map(|h| h.etag) {
            return refuse(
                "archive-changed",
                "the archive's head changed while it was copied; is the world stopped? Nothing was taken away",
            );
        }
    }
    still()?;
    let ours = format!("{label} {taken} {}", run.token);
    let when = mark.as_ref().map_or(When::Absent, |m| When::Is(&m.etag));
    let other = || {
        err(
            "archive-remake-other",
            "another remake of this archive runs: this one stops here",
        )
    };
    history
        .put(MARK, ours.as_bytes(), when)
        .map_err(|e| match e.name {
            "precondition-failed" => other(),
            _ => e,
        })?;
    // A run whose mark another has taken over removes nothing more. The mark is read right before each try, also when the
    // one before got no answer: the store has no removal under a condition, so one request's time stays open.
    let raw = Under {
        store,
        prefix: prefix.to_owned(),
    };
    let remove = |key: &str| {
        let mut lost = false;
        tried(key, || {
            match raw.get(MARK)? {
                Some(m) if m.bytes == ours.as_bytes() => {}
                // Its own removal got no answer and was done.
                None if lost && key == MARK => return Ok(()),
                _ => return Err(other()),
            }
            let answer = raw.delete(key);
            lost |= matches!(&answer, Err(e) if e.name == "store-unreachable");
            answer
        })
    };
    // From here on every object under `archive/` has its copy, or was made of the shipped records by a run cut off.
    remove("archive/head")?;
    for key in history.list("archive/")? {
        remove(&key)?;
    }
    let mut log = Shipped::new(&mut piece, base.is_some())?;
    let mut packer = match &base {
        Some(base) => Packer::open_based(&history, "", base)?,
        None => Packer::open(&history, "", &log.header, head.root, head.kind.clone())?,
    };
    while let Some(n) = log.next()? {
        packer.push(n.number, n.bytes)?;
    }
    packer.flush()?;
    let end = log.number;
    let new = head_of(&history)?.ok_or_else(|| err("archive-missing", "the new head"))?;
    let reach = same(compared(&history, &new, &mut piece)?)?;
    if reach != end {
        return refuse("archive-gap", format!("made again to {reach}, not {end}"));
    }
    remove(MARK)?;
    let past = |reach: u64| match reach > end {
        true => format!(" and reached {reach}: what is past the log's end, {end}, is only there"),
        false => format!(" and reached {reach}"),
    };
    let unread = "; how far it reached is not readable".to_owned();
    let before = if label == taken {
        let rows = archive::closed_rows(&aside, &head).ok();
        let last = rows.as_ref().and_then(|rows| rows.last());
        last.map_or(unread, |r| past(r.first.saturating_add(r.count)))
    } else {
        // Told only: the remake is done.
        let copy = under(format!("aside/{taken}/{prefix}"));
        if copy.list("archive/").is_ok_and(|keys| keys.is_empty()) {
            return Ok(format!(
                "made again from the shipped log: {}; nothing was left of the one before. The head and base are those of \
                 the copy aside/{label}/",
                counted(reach, &new)
            ));
        }
        let left = objects_reach(&copy);
        format!(
            "{}. The new one's head and base are those of the copy aside/{label}/",
            left.ok().flatten().map_or(unread, past)
        )
    };
    Ok(format!(
        "made again from the shipped log: {}; the one before is under aside/{taken}/{before}",
        counted(reach, &new)
    ))
}

#[cfg(test)]
mod tests;
