//! `ops archive-compare` and `ops archive-remake`: whether a world's archive is its log's, and the remedy when it is not
//! (`archive-source-mismatch`). Runbook: `v2/docs/runbook/world-restarting.md`, "An archive that is not the log's".
//!
//! ```text
//! ops archive-compare <instance> (--dir <world folder> | --generation <label|none>) [--store <store>]
//! ops archive-remake  <instance> (--dir <world folder> | --generation <label|none>) [--store <store>]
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
//! nothing else does. With `--dir` it holds the log's lock, and it stops if the world's directory record is written
//! meanwhile. From before the first removal until the new one is compared the store holds a mark ([`MARK`]) with the run's
//! own token; a run that was cut off is finished by the next, which takes the mark over. One run at a time: one whose
//! mark is no longer its own removes nothing more.
//!
//! The store is `--store`, else `$WORLDD_STORE`, else `$DIRECTORY_STORE_URL`, as `ops world-restore` reads it. The world's
//! store generation has to be said, by its folder (whose `generation` file names it) or by its label: without it the tool
//! would read the archive of an earlier life of the world.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use archive::{Head, Packer, R, Row, refuse};
use directoryd::directory::store::{Object, Store, When};
use replica::directory::WorldRecord;
use replica::effects::Header;
use replica::encode::to_hex;
use supervisor::bucket::{Bucket, Generation, Under};
use worldd::shipping::{self, Piece};

use crate::world::err;
use crate::world_restore::ReadOnly;

/// Beside the archive while it is made again: the label under `aside/` that holds the one before, and the run's token.
const MARK: &str = "archive.remake";

struct Asked {
    instance: String,
    /// Where the world's history is in the store.
    prefix: String,
    /// Where the shipped pieces of its log are.
    pieces: String,
    /// What the labels of its archives put aside begin with: its store generation is in them, whose objects lie apart.
    copies: String,
    dir: Option<PathBuf>,
    store: Tried<Generation<Bucket>>,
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

fn asked(args: &[String], command: &str) -> R<Asked> {
    let usage = || {
        err(
            "usage",
            &format!(
                "ops {command} <instance> (--dir <world folder> | --generation <label|none>) [--store <store>]"
            ),
        )
    };
    let arg = |name: &str| {
        let at = args.iter().position(|a| a == name);
        at.and_then(|k| args.get(k + 1)).cloned()
    };
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let instance = args.first().ok_or_else(usage)?;
    let world = supervisor::World::parse(instance).map_err(|e| err("usage", &e))?;
    let dir = arg("--dir").map(PathBuf::from);
    let label = match (arg("--generation"), &dir) {
        (Some(label), None) => Some(label).filter(|l| l != "none"),
        (None, Some(dir)) => {
            if !dir.join("world.json").is_file() {
                return refuse("usage", format!("{}: no world's folder", dir.display()));
            }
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
    let store = Tried(Generation::new(
        Bucket::from_spec(&spec)?.for_world(),
        world,
        label.as_deref(),
    ));
    let key = WorldRecord::key(&world.lineage, world.zone);
    let Some(record) = store.get(&key)? else {
        return refuse("record-missing", key.as_str());
    };
    Ok(Asked {
        instance: instance.clone(),
        prefix: format!("h/{instance}/{}/", to_hex(&world.lineage)),
        pieces: key.replacen("world/", "part/", 1) + "/",
        copies: format!("archive-{generation}-"),
        dir,
        record: WorldRecord::read(&record.bytes)?,
        key,
        store,
    })
}

/// How many of the log's pieces are read at once, and how many are held.
const AT_ONCE: usize = 16;
const HELD: usize = 64;

/// A store whose objects under one prefix are read ahead: a log has thousands of pieces, in the order of their keys, and
/// one after the other they take a round trip each. What is listed at the start is read [`HELD`] at a time, [`AT_ONCE`] at
/// once; any other key is asked for by itself, and so is one that gave no answer here. Says once a minute how far it is.
struct Ahead<S> {
    store: S,
    keys: Vec<String>,
    held: RefCell<BTreeMap<String, Object>>,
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
        let (store, next) = (&self.store, AtomicUsize::new(0));
        let read = Mutex::new(Vec::with_capacity(keys.len()));
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE.min(keys.len()) {
                s.spawn(|| {
                    while let Some(&key) = keys.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let answer = store.get(key);
                        read.lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push((key, answer));
                    }
                });
            }
        });
        let mut found = Ok(None);
        for (key, answer) in read.into_inner().unwrap_or_else(|e| e.into_inner()) {
            if key == asked {
                found = answer;
            } else if let Ok(Some(object)) = answer {
                held.insert(key.clone(), object);
            }
        }
        found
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

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.store.put(key, bytes, when)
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
    let a = asked(args, "archive-compare")?;
    let store = ReadOnly(&a.store);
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
    let a = asked(args, "archive-remake")?;
    let _log = a.dir.as_deref().map(held_log).transpose()?;
    let pieces = Ahead::over(&a.store, &a.pieces)?;
    let piece = to_the_mark(a.record.mark, |at| {
        Ok(shipping::piece_at(&pieces, &a.record, at)?.map(|p| p.1))
    });
    // A running world ships, and each time writes its record.
    let still = || match a.store.get(&a.key)? {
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
    };
    let done = remade(&a.store, &a.prefix, &run, still, piece)?;
    println!("archive-remake: {}: {done}", a.instance);
    Ok(())
}

/// The lock of the log in the world's folder, as long as the file is kept: a world that runs has it, and one cannot
/// start meanwhile. None when the folder has no log.
fn held_log(dir: &Path) -> R<Option<File>> {
    let path = dir.join("log");
    let file = match File::open(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return refuse("io", format!("{}: {e}", path.display())),
        Ok(file) => file,
    };
    if file.try_lock().is_err() {
        return refuse(
            "log-locked",
            "the world runs, or another remake of its archive does",
        );
    }
    Ok(Some(file))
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
}

/// No head: a world that has not begun an archive has nothing of one either, and no copy of one put aside.
fn none_begun<S: Store>(store: &S, prefix: &str, copies: &str) -> R<()> {
    let left = store.list(&format!("{prefix}archive/"))?.len();
    let aside = store.list(&format!("aside/{copies}"))?;
    let aside = aside.iter().find(|k| k.contains(&format!("/{prefix}")));
    if left == 0 && aside.is_none() {
        return Ok(());
    }
    refuse(
        "archive-head-missing",
        format!(
            "the archive has no head, but {left} objects of it are there{}: keep all of it as it is",
            aside.map_or_else(String::new, |k| format!(", and a copy put aside ({k})"))
        ),
    )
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
    let history = Under {
        store,
        prefix: prefix.to_owned(),
    };
    let mark = history.get(MARK)?;
    // The mark: the copy's label, and the token of the run that goes on with it.
    let label = match &mark {
        Some(m) => std::str::from_utf8(&m.bytes)
            .ok()
            .and_then(|m| Some(m.rsplit_once(' ')?.0.to_owned()))
            .ok_or_else(|| err("archive-bad", "the remake's mark names no label"))?,
        None => format!("{}{}", run.copies, run.at),
    };
    let aside = Under {
        store,
        prefix: format!("aside/{label}/{prefix}"),
    };
    let live = match &mark {
        Some(_) => None,
        None => {
            let Some(live) = history.get("archive/head")? else {
                none_begun(store, prefix, &run.copies)?;
                return Ok("no archive yet: the world's next start begins one".into());
            };
            let head = Head::read(&live.bytes)?;
            match compared(&history, &head, &mut piece) {
                Ok(Compared::Same(reach)) => {
                    return Ok(format!(
                        "nothing changed: the archive's {} are the log's",
                        counted(reach, &head)
                    ));
                }
                Ok(ahead @ Compared::Ahead { .. }) => {
                    same(ahead)?;
                }
                Ok(Compared::Differs { .. }) => {}
                // An object or a list of it that is missing or damaged. Its base is not made again.
                Err(e)
                    if [
                        "archive-missing",
                        "archive-hash",
                        "archive-crc",
                        "archive-gap",
                    ]
                    .contains(&e.name) => {}
                Err(e) => return Err(e),
            }
            archive::stored_base(&history, "", &head)?;
            Some(live)
        }
    };
    // Every piece is read once before anything is taken away.
    let mut log = Shipped::new(&mut piece, true)?;
    while log.next()?.is_some() {}
    if let Some(live) = live {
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
        if history
            .get("archive/head")?
            .is_none_or(|h| h.etag != live.etag)
        {
            return refuse(
                "archive-changed",
                "the archive's head changed while it was copied; is the world stopped? Nothing was taken away",
            );
        }
    }
    still()?;
    let ours = format!("{label} {}", run.token);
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
    // Read before each removal: a run whose mark another has taken over removes nothing more.
    let held = || match history.get(MARK)? {
        Some(m) if m.bytes == ours.as_bytes() => Ok(()),
        _ => Err(other()),
    };
    // From here on every object under `archive/` has its copy, or was made of the shipped records by a run cut off.
    let head = head_of(&aside)?.ok_or_else(|| err("archive-missing", "the copied head"))?;
    let base = archive::stored_base(&aside, "", &head)?;
    held()?;
    history.delete("archive/head")?;
    for key in history.list("archive/")? {
        held()?;
        history.delete(&key)?;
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
    held()?;
    history.delete(MARK)?;
    let rows = archive::closed_rows(&aside, &head).ok();
    let before = match rows.as_ref().and_then(|rows| rows.last()) {
        None => "; how far it reached is not readable".into(),
        Some(r) if r.first.saturating_add(r.count) > end => format!(
            " and reached {}: what is past the log's end, {end}, is only there",
            r.first.saturating_add(r.count)
        ),
        Some(r) => format!(" and reached {}", r.first.saturating_add(r.count)),
    };
    Ok(format!(
        "made again from the shipped log: {}; the one before is under aside/{label}/{before}",
        counted(reach, &new)
    ))
}

#[cfg(test)]
mod tests;
