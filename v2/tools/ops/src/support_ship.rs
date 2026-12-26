//! `ops support-ship [--check]` (#9580): puts what a restore needs of a world beside its log, and what may lie only on
//! this machine, into the backup bucket: its support, its `facts.json` and its `world.json`, and the `generation` of one
//! whose log lies under a label of its own ([`LABEL`]), sealed and named as the world's own shipper names them
//! ([`backup::object_key`]), so `ops world-restore` finds them there. For worlds that do
//! not start by themselves (archived, asleep) or were never started by a build that ships its support. It ships no log,
//! but by hand it asks whether the world's store holds one, for without it nothing of the world comes back. Runbook:
//! `v2/docs/runbook/restore-stores.md` ("Every world's support in the bucket").
//!
//! ```text
//! ops support-ship [--check] [--in-release] [--most-mb <n>] [--world <instance>]...
//! ```
//!
//! - **`--check`** writes nothing. One line a world on stdout, by the first that is so:
//!   - `missing <instance>: <why>`: its three copies are not all in the bucket and the folder's. The why begins with one of
//!     [`ABSENT`], [`UNFIT`] (another one, or one that does not open), [`NOTHING`] (the folder is gone or broken and the
//!     bucket holds no whole copy either, so nothing is left to ship) or [`UNJUDGED`] (a fault of this world's own).
//!   - `log-missing <instance>: <why>`: the three are there and its log is not, or not to the folder's end ([`log_of`]).
//!   - `fits <instance>: (...)`: the three and the log are there, so the world comes back without this machine. Its
//!     Souls' words and the gateway's uploads are not looked at: a world ships those itself when it runs.
//!   - `unread <instance>: <why>`: the bucket or the world's store gave no answer about it.
//!
//!   Without `--check` the same lines follow what was written.
//! - **`--in-release` does not look at the logs,** for a release only asks whether a template may go, and it is timed. Its
//!   word for a world whose three copies are there is `support-fits`, never `fits`.
//! - **Exit:** 0 every world fits, 1 some are missing or lack their log, 2 wrong use, 3 it could not ask (a setting, the
//!   bucket or the world list; one `unread` world is enough), or it refused (below).
//! - **It writes only where nothing lies** (create-only, then read back and compared), so it never replaces a world's
//!   own copy and a second run beside it changes nothing. Only with `--in-release` is a copy that differs from the
//!   folder, or does not open, replaced, for a release changes the entries of a world it does not start: only where the
//!   world does not run and this folder is the one that last claimed it ([`another`]), its folder is whole and has every
//!   file of the bucket's copy that `boot` does not name ([`lost`]), and the bucket's copy has first been put aside
//!   (`aside/support-ship/<its hash>/<its key>`) and read back. A `replaced` line says where. Nothing is ever deleted,
//!   and no world is stopped, started or locked.
//! - **By hand it refuses while a release runs:** a `release.sh` that moves, places or rolls back ([`STEPS`]), or a
//!   world with entries a release has staged (`entries.next`, `entries.swapping`). `--in-release` is the release's own call.
//! - It says how many files and bytes would go before it writes any, and refuses when that is over `--most-mb`
//!   ([`MOST_MB`]).
//!
//! **How a copy is compared:** SHA-256 of the store's whole copy as the world's shipper packs it ([`backup::pack`]: every
//! file's path and bytes), the folder's against the bucket's, opened. A copy older than the folder therefore never
//! fits. One exception: a running world ships a change by itself within its interval ([`Entry::ship_s`]), so a file that
//! differs and is younger than two intervals does not count. One that is gone from the world's own folder has no date to
//! go by, and counts at once.
//!
//! **Whether a folder is whole** ([`whole`]): `boot` names the facts, the entries and the rest by hash. A fork's must hold
//! to the letter, as at its start ([`worldd::boot::fork_fits`]). A seeded world's `boot` is not written again when a
//! release changes entries, so there the facts must be `boot`'s, every file it names must be there, and every entry must
//! read as one: a changed entry that still reads is not told from a damaged one, and the line says how many differ. A
//! folder whose restore was cut off ([`backup::finished`]) is never whole.
//!
//! The settings are the world's own: `$WORLDS_ROOT` (default `/var/lib/souls/worlds`), `$SOULS_BACKUP_URL`,
//! `$SOULS_BACKUP_KEY_FILE` and, for the world list and the logs, the directory's store (`DIRECTORY_STORE_*`, else the
//! folder `$WORLDS_ROOT/directory`; for the logs `WORLDD_STORE` before it, as a world reads it).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use archive::{R, refuse};
use backup::{Bucket, Entry, Files, Key, object_key, pack, unpack, world_stores};
use directoryd::directory::folder::Folder;
use directoryd::directory::s3::S3;
use directoryd::directory::store::{Object, Store, When};
use replica::directory::WorldRecord;
use replica::durability::Token;
use replica::encode::{Name, Value, decode, to_hex};
use replica::ids::sha256;
use replica::rules::json::{self, Value as Json};
use sim::log::{HEADER_LEN, compact, recover, recover_from};
use supervisor::World;
use supervisor::bucket::Generation;
use worldd::{backup_claim, shipping};

/// A `missing` line's first words, fixed: a release's own check reads them.
pub const ABSENT: &str = "not in the bucket";
pub const UNFIT: &str = "there but does not fit";
pub const NOTHING: &str = "nothing left to ship";
pub const UNJUDGED: &str = "could not be judged";

/// A `log-missing` line's first words, fixed too.
pub const LOG_ABSENT: &str = "not in the store";
pub const LOG_UNREADABLE: &str = "there but does not read";
pub const LOG_SHORT: &str = "there but ends early";

/// How long a running world has to ship the records its log had when it was looked at: twice what it takes at most
/// ([`shipping::LOSS_BAR_US`]).
const LOG_WAIT: Duration = Duration::from_secs(20);

/// The most that is sent without `--most-mb`, in MB (10^6 bytes).
pub const MOST_MB: u64 = 1_000;

/// The world's stores this ships, by their names in the list, and the file each is of.
const STORES: [(&str, &str); 3] = [
    ("support", "support"),
    ("facts", "facts.json"),
    ("world-json", "world.json"),
];

/// Shipped and compared as those are, where a world has it: the label of the place its log is in (#4954). A restore
/// without the folder has it from the bucket alone, and with another or none it reads another log, or finds none.
const LABEL: (&str, &str) = ("generation", supervisor::GENERATION_FILE);

/// Worlds looked at at once: the wait is the bucket's, and a large world is held in memory a few times over (some
/// 100 MB for one of 25), beside the worlds this machine serves.
const AT_ONCE: usize = 4;

const USAGE: &str =
    "ops support-ship [--check] [--in-release] [--most-mb <n>] [--world <instance>]...";

struct Args {
    check: bool,
    in_release: bool,
    most: u64,
    only: BTreeSet<String>,
}

fn args_of(args: &[String]) -> Option<Args> {
    let mut a = Args {
        check: false,
        in_release: false,
        most: MOST_MB * 1_000_000,
        only: BTreeSet::new(),
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--check" => a.check = true,
            "--in-release" => a.in_release = true,
            "--most-mb" => a.most = it.next()?.parse::<u64>().ok()?.checked_mul(1_000_000)?,
            "--world" => {
                let w = it.next()?;
                World::parse(w).ok()?;
                a.only.insert(w.clone());
            }
            _ => return None,
        }
    }
    Some(a)
}

/// `ops support-ship ...`: its exit code.
pub fn run(args: &[String]) -> i32 {
    let Some(args) = args_of(args) else {
        eprintln!("usage: {USAGE}");
        return 2;
    };
    match ship(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("support-ship: could not ask: {}: {}", e.name, e.detail);
            3
        }
    }
}

/// How a world stands on this machine.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Life {
    Running,
    Archived,
    Asleep,
    Held,
    Stopped,
    /// Starting, restarting, or no record of it: it may run at any moment.
    Unknown,
}

impl Life {
    fn text(self) -> &'static str {
        match self {
            Life::Running => "running",
            Life::Archived => "archived",
            Life::Asleep => "asleep",
            Life::Held => "held",
            Life::Stopped => "stopped",
            Life::Unknown => "not serving, not known to be stopped",
        }
    }

    /// Whether nothing but this command writes the world's copies now.
    fn still(self) -> bool {
        !matches!(self, Life::Running | Life::Unknown)
    }
}

/// One world to look at: its folder here, or its row in the world list alone.
struct Place {
    world: World,
    name: String,
    dir: PathBuf,
    template: Option<String>,
    archived: bool,
    /// Its row names a machine of its own: this folder may be one it left behind.
    elsewhere: bool,
}

/// What the look at one store of a world found.
enum State {
    /// The bucket's copy is the folder's.
    Same,
    /// It differs in a file so young that the running world still ships it itself.
    Young,
    /// The folder is gone or broken, and the bucket's copy is whole.
    Kept,
    Absent,
    /// The bucket's copy is another one, or one that does not open (`shut`): its ETag, and the hash it is put aside
    /// under, of what it holds or of its sealed bytes.
    Unfit {
        etag: String,
        hash: [u8; 32],
        shut: bool,
        /// Files it holds that the folder lacks and `boot` does not name: the folder may be the poorer one.
        lost: Vec<String>,
    },
    Nothing(String),
}

/// What is there of a world's log.
enum Log {
    /// `--in-release`: not looked at.
    Unasked,
    /// To this record, which is all the folder has, last written then; or why the folder's could not be compared.
    To(u64, Result<Option<SystemTime>, String>),
    Missing(String),
}

/// One world looked at.
struct Look {
    life: Life,
    elsewhere: bool,
    made: String,
    note: String,
    states: Vec<(&'static str, State, u64, usize)>,
    /// The hashes of the folder's copies, for the write.
    hashes: BTreeMap<&'static str, [u8; 32]>,
    log: Log,
    /// How many of its supports the bucket keeps ([`backup::Supports`]), of every store generation, and their bytes; or
    /// the refusal they could not be counted for. `None` in a release, which does not ask: a count judges nothing.
    kept: Option<Result<(usize, u64), &'static str>>,
}

struct Machine {
    root: PathBuf,
    bucket: Bucket,
    key: Key,
    read: AtomicU64,
    /// How many copies the key opened, and how many it did not.
    opened: AtomicUsize,
    shut: AtomicUsize,
}

fn ship(args: &Args) -> R<i32> {
    let root = std::env::var_os("WORLDS_ROOT")
        .map_or_else(|| PathBuf::from("/var/lib/souls/worlds"), PathBuf::from);
    if !args.in_release
        && let Some(why) = releasing(&root)?
    {
        return refuse(
            "support-ship-release",
            format!("a release is running ({why}): run this again when it has ended"),
        );
    }
    let Some(bucket) = Bucket::from_env() else {
        return refuse("backup-url", "SOULS_BACKUP_URL is not set");
    };
    let Some(key) = Key::from_env() else {
        return refuse("backup-key", "SOULS_BACKUP_KEY_FILE is not set");
    };
    let machine = Machine {
        bucket: bucket?.for_world(),
        key: key?,
        read: AtomicU64::new(0),
        opened: AtomicUsize::new(0),
        shut: AtomicUsize::new(0),
        root,
    };
    let (places, passed) = places(&machine.root, &args.only)?;
    let t0 = now();
    let logs = match args.in_release {
        true => None,
        false => Some(log_store(&machine.root)?),
    };
    let looks = each(&places, |p| look(&machine, p, logs.as_ref()));

    // A key that opens nothing is more likely the wrong one than every copy damaged: then none is judged, and none is
    // replaced by one sealed with it.
    let count = |n: &AtomicUsize| n.load(Ordering::Relaxed);
    if count(&machine.shut) > 0 && count(&machine.opened) == 0 {
        return refuse(
            "backup-key",
            format!(
                "it opens none of the {} copies looked at: another passphrase's?",
                count(&machine.shut)
            ),
        );
    }

    // What would go, said before anything does.
    let goes = |l: &Look, s: &State| match s {
        State::Absent => true,
        State::Unfit { lost, .. } => {
            args.in_release && l.life.still() && !l.elsewhere && lost.is_empty()
        }
        _ => false,
    };
    let (mut copies, mut files, mut bytes) = (0, 0, 0);
    for l in looks.iter().filter_map(|l| l.as_ref().ok()) {
        for (_, _, b, f) in l.states.iter().filter(|s| goes(l, &s.1)) {
            (copies, files, bytes) = (copies + 1, files + f, bytes + b);
        }
    }
    let would = if args.check { "would go" } else { "go" };
    say(&format!(
        "support-ship: {copies} copies ({files} files, {bytes} bytes) {would} to the bucket"
    ));
    if bytes > args.most {
        say(&format!(
            "support-ship: that is over {} MB: {}. Allow more with --most-mb <n>",
            args.most / 1_000_000,
            if args.check {
                "a run would stop here"
            } else {
                "stopped, nothing written"
            }
        ));
        if !args.check {
            return Ok(3);
        }
    }

    let looks: Vec<R<Look>> = if args.check {
        looks
    } else {
        places
            .iter()
            .zip(looks)
            .map(|(p, l)| {
                let mut l = l?;
                write(&machine, p, &mut l, &goes)?;
                Ok(l)
            })
            .collect()
    };
    let (mut fit, mut missing, mut logless, mut unread) = (0, 0, 0, 0);
    for (p, l) in places.iter().zip(&looks) {
        let name = &p.name;
        match l {
            // The question failed, for this world or for all.
            Err(e) if no_answer(e) => {
                unread += 1;
                say(&format!("unread {name}: {}: {}", e.name, e.detail));
            }
            Err(e) => {
                missing += 1;
                say(&format!(
                    "missing {name}: {UNJUDGED}: {}: {}",
                    e.name, e.detail
                ));
            }
            Ok(l) => match (lacks(l), &l.log) {
                (Some(why), _) => {
                    missing += 1;
                    say(&format!("missing {name}: {why} ({})", about(l)));
                }
                (None, Log::Missing(why)) => {
                    logless += 1;
                    say(&format!("log-missing {name}: {why} ({})", about(l)));
                }
                (None, Log::Unasked) => {
                    fit += 1;
                    say(&format!("support-fits {name}: ({})", about(l)));
                }
                (None, Log::To(..)) => {
                    fit += 1;
                    say(&format!("fits {name}: ({})", about(l)));
                }
            },
        }
    }
    let counts = || looks.iter().flatten().filter_map(|l| l.kept);
    let (kept, kept_bytes) = counts()
        .flatten()
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let kept = match (args.in_release, counts().filter(Result::is_err).count()) {
        (true, _) => "not counted".to_owned(),
        (false, 0) => format!("{kept}, {kept_bytes} bytes"),
        (false, n) => format!("{kept}, {kept_bytes} bytes, and those of {n} worlds not counted"),
    };
    let logs = match args.in_release {
        true => "their logs not looked at".to_owned(),
        false => format!("{logless} without their log"),
    };
    say(&format!(
        "support-ship: {} worlds: {fit} fit, {missing} missing, {logs}, {unread} unread{}; supports kept: {kept}; \
         {} bytes read in {} ms",
        places.len(),
        match passed {
            0 => String::new(),
            n => format!("; on another machine by the world list, not looked at: {n}"),
        },
        machine.read.load(Ordering::Relaxed),
        ms_since(t0)
    ));
    Ok(match (unread, missing + logless) {
        (0, 0) => 0,
        (0, _) => 1,
        _ => 3,
    })
}

/// Whether a refusal is the bucket's or the store's, which gave no answer, and not a fault of the one world.
fn no_answer(e: &replica::effects::Refusal) -> bool {
    matches!(
        e.name,
        "store-unreachable" | "store-error" | backup_claim::UNREAD
    )
}

fn say(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

#[allow(clippy::disallowed_methods)] // Operations: how long a look takes is wall time.
fn now() -> Instant {
    Instant::now()
}

#[allow(clippy::disallowed_methods)] // As above.
fn ms_since(t: Instant) -> u128 {
    t.elapsed().as_millis()
}

/// `f` of each place, [`AT_ONCE`] at a time, in the places' order.
fn each<T: Send>(places: &[Place], f: impl Fn(&Place) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, T)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE.min(places.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(p) = places.get(i) else { return };
                    let out = f(p);
                    done.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((i, out));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, t)| t).collect()
}

/// The steps of `release.sh` that change what a world's folder holds, or may start one.
const STEPS: [&str; 7] = [
    "move",
    "placement",
    "rollback",
    "reseed",
    "reseed-undo",
    "entries",
    "bodies",
];

/// The step of a release that a process's command line is, if it is one: `... release.sh <step> ...`, or as
/// `release.sh remote` runs itself on a machine, `bash -s -- <step> ...` with the script on its input.
fn step(words: &[String]) -> Option<&str> {
    let name = |w: &String| w.rsplit('/').next().unwrap_or_default().to_owned();
    let at = match words.iter().position(|w| name(w) == "release.sh") {
        Some(i) => i + 1,
        None if words.first().map(name).as_deref() == Some("bash") => {
            words.windows(2).position(|w| w == ["-s", "--"])? + 2
        }
        None => return None,
    };
    let word = words.get(at)?;
    STEPS.contains(&word.as_str()).then_some(word)
}

/// What of a release is running on this machine, for a run by hand. A release leaves no mark of its own: its process
/// ([`step`]) and the entries it stages are what can be seen.
fn releasing(root: &Path) -> R<Option<String>> {
    for (name, dir) in folders(root)? {
        for staged in [supervisor::deploy::ENTRIES_NEXT, "entries.swapping"] {
            if dir.join(staged).exists() {
                return Ok(Some(format!("{name} has {staged}")));
            }
        }
    }
    let Ok(procs) = std::fs::read_dir("/proc") else {
        return Ok(None);
    };
    for p in procs.flatten() {
        let Ok(line) = std::fs::read(p.path().join("cmdline")) else {
            continue;
        };
        let words: Vec<String> = line
            .split(|b| *b == 0)
            .map(|w| String::from_utf8_lossy(w).into_owned())
            .collect();
        if let Some(step) = step(&words) {
            return Ok(Some(format!("release.sh {step}")));
        }
    }
    Ok(None)
}

/// The world folders under `root`, by name; what is not a world's (a restore's stage) is passed over.
fn folders(root: &Path) -> R<Vec<(String, PathBuf)>> {
    let at = root.join("worlds");
    let read =
        std::fs::read_dir(&at).or_else(|e| refuse("io", format!("{}: {e}", at.display())))?;
    let mut out = Vec::new();
    for e in read {
        let e = e.or_else(|e| refuse("io", format!("{}: {e}", at.display())))?;
        let name = e.file_name().to_string_lossy().into_owned();
        if World::parse(&name).is_ok() {
            out.push((name, e.path()));
        }
    }
    out.sort();
    Ok(out)
}

/// The directory's store: the bucket its settings name, else its folder on this machine.
fn directory_store(root: &Path) -> R<Bucket> {
    Ok(match S3::from_env() {
        Some(s) => Bucket::S3(s?),
        None => Bucket::Folder(Folder::new(root.join("directory"))),
    })
}

/// The store the worlds ship their logs to, as a world finds it.
fn log_store(root: &Path) -> R<Bucket> {
    let own = std::env::var("WORLDD_STORE").ok();
    let store = match own.filter(|v| !v.trim().is_empty()) {
        Some(spec) => Bucket::from_spec(&spec)?,
        None => directory_store(root)?,
    };
    Ok(store.for_world())
}

/// Every world of this machine: its folders, and the rows of the world list whose folder is gone. A row placed on
/// another machine is that machine's to look at: how many were passed over so.
fn places(root: &Path, only: &BTreeSet<String>) -> R<(Vec<Place>, usize)> {
    let list = directory_store(root)?.get("world-list")?;
    let rows = match &list {
        None => Json::Arr(Vec::new()),
        Some(o) => std::str::from_utf8(&o.bytes)
            .map_err(|e| e.to_string())
            .and_then(json::parse)
            .and_then(|v| v.get("worlds").cloned().ok_or("no worlds".into()))
            .or_else(|e| refuse("world-list", e))?,
    };
    let fences = supervisor::archive_fences();
    let place = |name: &str, dir: PathBuf, row: Option<&Json>| {
        let world = World::parse(name).or_else(|e| refuse("world-name", e))?;
        let state = row.and_then(|r| r.get("archive")?.get("state")?.str());
        Ok(Place {
            archived: fences.join(name).exists() || matches!(state, Some("archived" | "archiving")),
            template: row.and_then(|r| Some(r.get("template")?.str()?.to_owned())),
            elsewhere: row.and_then(|r| r.get("machine")?.str()).is_some(),
            name: name.to_owned(),
            world,
            dir,
        })
    };
    let mut by_name: BTreeMap<String, &Json> = BTreeMap::new();
    for r in rows.arr().unwrap_or_default() {
        let text = |k: &str| r.get(k).and_then(Json::str);
        if let (Some(l), Some(z)) = (text("lineage"), text("zone")) {
            by_name.insert(format!("{l}-{}", z.replace(':', "-")), r);
        }
    }
    let mut out = Vec::new();
    for (name, dir) in folders(root)? {
        let row = by_name.remove(&name);
        out.push(place(&name, dir, row)?);
    }
    let mut passed = 0;
    for (name, r) in by_name {
        if r.get("machine").and_then(Json::str).is_some() {
            passed += 1;
        } else if World::parse(&name).is_ok() {
            let dir = root.join("worlds").join(&name);
            out.push(place(&name, dir, Some(r))?);
        } else {
            eprintln!("support-ship: a row of the world list names no world: {name}");
        }
    }
    if let Some(w) = only.iter().find(|w| !out.iter().any(|p| p.name == **w)) {
        return refuse(
            "support-ship-world",
            format!("no world {w} on this machine"),
        );
    }
    out.retain(|p| only.is_empty() || only.contains(&p.name));
    Ok((out, passed))
}

/// How the world stands: running when its socket answers, whatever else is said of it.
fn life(root: &Path, p: &Place) -> Life {
    let socket = supervisor::deploy::served_socket(root, &p.world);
    if std::os::unix::net::UnixStream::connect(socket).is_ok() {
        return Life::Running;
    }
    if p.archived {
        return Life::Archived;
    }
    let events = supervisor::health::read(root, &p.name);
    match supervisor::health::judge(&events, unix_ms()).state {
        "asleep" => Life::Asleep,
        "held" => Life::Held,
        "stopped" => Life::Stopped,
        _ => Life::Unknown,
    }
}

#[allow(clippy::disallowed_methods)] // Operations: a restart record and a file's age are wall time.
fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The world's stores this ships, each with its line of the list.
fn stores(p: &Place) -> R<Vec<(&'static str, Entry)>> {
    let all = world_stores(&to_hex(&p.world.lineage))?;
    let mut out = Vec::new();
    for (name, _) in STORES.into_iter().chain([LABEL]) {
        let Some(e) = all.iter().find(|e| e.name == name) else {
            return refuse("stores-list", format!("no line {name}"));
        };
        out.push((name, e.clone()));
    }
    Ok(out)
}

/// The folder's copy of one store, as the world's shipper takes it (its path with the world's own prefix off).
fn copy_of(p: &Place, e: &Entry) -> R<Option<Files>> {
    let prefix = format!("worlds/{}/", to_hex(&p.world.lineage));
    let local = Entry {
        path: e.path.strip_prefix(&prefix).unwrap_or(&e.path).to_owned(),
        ..e.clone()
    };
    backup::copy(&p.dir, &local, &BTreeMap::new(), Path::new(""))
}

/// The folder's copies and whether it is whole, judged between two reads that agree: a file a running world writes
/// meanwhile is never half of one moment and half of another.
#[allow(clippy::type_complexity)]
fn folder(p: &Place) -> R<(BTreeMap<&'static str, Files>, Result<Whole, String>)> {
    match backup::finished(&p.dir) {
        Err(e) if e.name == backup::UNFINISHED => {
            return Ok((BTreeMap::new(), Err("a restore into it was cut off".into())));
        }
        r => r?,
    }
    let stores = stores(p)?;
    let read = || -> R<BTreeMap<&'static str, Files>> {
        let mut out = BTreeMap::new();
        for (name, e) in &stores {
            if let Some(f) = copy_of(p, e)? {
                out.insert(*name, f);
            }
        }
        Ok(out)
    };
    for _ in 0..10 {
        let before = match read() {
            Err(e) if e.name == "io" => return Ok((BTreeMap::new(), Err(e.detail))),
            r => r?,
        };
        let whole = whole(&p.dir, &p.name);
        if read()? == before {
            return Ok((before, whole));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    refuse(
        "folder-changing",
        "its files did not stand still for ten reads",
    )
}

/// A folder that is whole: whether it is a fork, and what the judging could not tell.
struct Whole {
    fork: bool,
    note: String,
}

/// Whether `dir` holds what `boot` says a start needs (the module's text); else what is wrong.
fn whole(dir: &Path, name: &str) -> Result<Whole, String> {
    let read = |f: &str| std::fs::read(dir.join(f)).map_err(|e| format!("{f}: {e}"));
    let text = |f: &str| String::from_utf8(read(f)?).map_err(|_| format!("{f}: not text"));
    let parsed = |f: &str| json::parse(&text(f)?).map_err(|e| format!("{f}: {e}"));
    let meta = parsed("world.json")?;
    if meta.get("name").and_then(Json::str) != Some(name) {
        return Err("world.json: not this world's".into());
    }
    let fork = meta.get("fork") == Some(&Json::Bool(true));
    if !dir.join("boot").exists() {
        return Err(
            "no boot in it: damaged, or a world made without one; no start writes it".into(),
        );
    }
    let boot = read("boot")?;
    let (facts, kinds, named) = manifest(&boot).ok_or("boot does not read")?;
    if facts != sha256(&read("facts.json")?) {
        return Err("facts.json is not the one boot names".into());
    }
    let mut entries = 0;
    if dir.join("entries").is_dir() {
        let list = std::fs::read_dir(dir.join("entries")).map_err(|e| format!("entries: {e}"))?;
        for e in list {
            let file = e.map_err(|e| format!("entries: {e}"))?.file_name();
            let file = format!("entries/{}", file.to_string_lossy());
            let entry = parsed(&file)?;
            if entry.get("format").and_then(Json::str) != Some("souls-entry/1")
                || entry.get("kind").and_then(Json::str).is_none()
            {
                return Err(format!("{file} is not an entry"));
            }
            entries += 1;
        }
    }
    for f in ["moves.json", "entry.json", "births.json", "stock.json"] {
        if dir.join(f).exists() {
            parsed(f)?;
        }
    }
    // Every file `boot` names is there and reads, the body catalogue too.
    let names: Vec<String> = named.iter().map(|(n, _)| n.clone()).collect();
    let now = worldd::boot::boot_of(dir, &kinds, &names).map_err(|e| format!("boot names {e}"))?;
    let mut note = String::new();
    if fork {
        // By the start's own rule: an entry a release changed stands for the one `boot` names (#10234).
        worldd::boot::fits(dir, &kinds).map_err(|_| "a file boot names differs")?;
        // A copy brought back alone has no header beside it; a world's folder does, and its start asks this first.
        if dir.join("header").exists() {
            worldd::boot::fork_fits(dir)?;
        }
    } else {
        let changed = manifest(&now).map_or(0, |(_, _, n)| {
            n.iter().zip(&named).filter(|(a, b)| a != b).count()
        });
        if changed > 0 {
            note = format!(
                "{changed} of {entries} entries changed since it was seeded, by a release or not"
            );
        }
    }
    Ok(Whole { fork, note })
}

/// What a `boot` names ([`worldd::boot::boot_of`]): the facts' hash, the kinds, and each entry file with its hash.
#[allow(clippy::type_complexity)]
fn manifest(boot: &[u8]) -> Option<([u8; 32], Vec<replica::encode::Name>, Vec<(String, Vec<u8>)>)> {
    let Value::Map(m) = decode(boot).ok()?.value else {
        return None;
    };
    let (Value::Bytes(facts), Value::Array(kinds), Value::Array(files)) =
        (m.get(&2)?, m.get(&3)?, m.get(&4)?)
    else {
        return None;
    };
    let kinds = kinds.iter().map(|k| match k {
        Value::Text(n) => Some(n.clone()),
        _ => None,
    });
    let files = files.iter().map(|f| match f {
        Value::Array(pair) => match (pair.first()?, pair.get(1)?) {
            (Value::Bytes(n), Value::Bytes(h)) => {
                Some((String::from_utf8(n.clone()).ok()?, h.clone()))
            }
            _ => None,
        },
        _ => None,
    });
    Some((
        facts.as_slice().try_into().ok()?,
        kinds.collect::<Option<_>>()?,
        files.collect::<Option<_>>()?,
    ))
}

/// A store whose reads are asked again, twice, when it gives no answer.
struct Asked<S>(S);

impl<S: Store> Asked<S> {
    fn again<T>(ask: impl Fn() -> R<T>) -> R<T> {
        let mut tries = 0;
        loop {
            match ask() {
                Err(e) if e.name == "store-unreachable" && tries < 2 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_secs(tries));
                }
                o => return o,
            }
        }
    }
}

impl<S: Store> Store for Asked<S> {
    fn get(&self, key: &str) -> R<Option<Object>> {
        Self::again(|| self.0.get(key))
    }
    fn head(&self, key: &str) -> R<Option<(u64, String)>> {
        Self::again(|| self.0.head(key))
    }
    fn put(&self, key: &str, _: &[u8], _: When) -> R<String> {
        refuse("store-error", format!("{key}: only read here"))
    }
    fn list(&self, prefix: &str) -> R<Vec<String>> {
        Self::again(|| self.0.list(prefix))
    }
}

/// The bucket's object under `k`: its ETag, its files, or its sealed bytes when they do not open (damaged, or sealed
/// under another passphrase).
struct Held {
    etag: String,
    files: Result<Files, Vec<u8>>,
}

impl Held {
    /// What it is put aside under ([`aside`]).
    fn hash(&self) -> [u8; 32] {
        match &self.files {
            Ok(f) => sha256(&pack(f)),
            Err(sealed) => sha256(sealed),
        }
    }
}

fn held(m: &Machine, k: &str) -> R<Option<Held>> {
    let Some(o) = Asked(&m.bucket).get(k)? else {
        return Ok(None);
    };
    m.read.fetch_add(o.bytes.len() as u64, Ordering::Relaxed);
    let opened = m.key.open(k, &o.bytes).and_then(|plain| unpack(&plain));
    let count = if opened.is_ok() { &m.opened } else { &m.shut };
    count.fetch_add(1, Ordering::Relaxed);
    Ok(Some(Held {
        etag: o.etag,
        files: opened.map_err(|_| o.bytes),
    }))
}

/// What the store `logs` holds of the world's log: the first piece from its newest checkpoint on, and every one after
/// it, as [`shipping::fetch`] walks them, though without the checkpoint's bytes. The folder's log is read first, so a
/// world that does not run must have shipped all of it, and a running one gets [`LOG_WAIT`] for what it had then.
fn log_of(m: &Machine, p: &Place, life: Life, logs: &Bucket) -> R<Log> {
    let mut mine = folder_log(&p.dir);
    for _ in 0..3 {
        // A running world compacts its log: its cut and its bytes may be read from both sides of that.
        if mine.is_ok() || life != Life::Running {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
        mine = folder_log(&p.dir);
    }
    let label = match supervisor::generation(&p.dir) {
        Ok(Some(g)) => Some(g),
        // As a restore finds it: the label the world's stores last shipped.
        Ok(None) if p.dir.exists() => None,
        Ok(None) => shipped_label(m, p)?,
        Err(e) => {
            return Ok(Log::Missing(format!(
                "{LOG_UNREADABLE}: its generation: {e}"
            )));
        }
    };
    let store = Asked(Generation::new(logs, p.world, label.as_deref()));
    let unread = |e: replica::effects::Refusal| match no_answer(&e) {
        true => Err(e),
        false => Ok(Log::Missing(format!(
            "{LOG_UNREADABLE}: {}: {}",
            e.name, e.detail
        ))),
    };
    let (record, from) = match resumes(&store, p) {
        Ok(Some(r)) => r,
        Ok(None) => {
            return Ok(Log::Missing(format!(
                "{LOG_ABSENT}: it holds no record of it"
            )));
        }
        Err(e) => return unread(e),
    };
    let mut header = std::fs::read(p.dir.join("header")).ok();
    let mut at = from;
    let end = now() + LOG_WAIT;
    loop {
        loop {
            match shipping::piece_at(&store, &record, at) {
                Ok(Some((_, piece, bytes))) => {
                    m.read.fetch_add(bytes as u64, Ordering::Relaxed);
                    // As the restore asks it: every piece names the one header.
                    if *header.get_or_insert_with(|| piece.header.clone()) != piece.header {
                        return Ok(Log::Missing(format!(
                            "{LOG_UNREADABLE}: the piece at record {at} has another header"
                        )));
                    }
                    at += piece.records.len() as u64;
                }
                Ok(None) => break,
                Err(e) => return unread(e),
            }
        }
        let behind = matches!(&mine, Ok(Some((have, _))) if at < *have);
        if behind && life == Life::Running && now() < end {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        return Ok(match mine {
            _ if at == from => Log::Missing(format!("{LOG_ABSENT}: no piece of it")),
            Ok(Some((have, _))) if behind => Log::Missing(format!(
                "{LOG_SHORT}: at record {at} of the folder's {have}"
            )),
            Ok(Some((_, written))) => Log::To(at, Ok(written)),
            Ok(None) => Log::To(at, Err("the folder has none to compare".into())),
            Err(e) => Log::To(
                at,
                Err(format!("the folder's own does not read: {}", e.name)),
            ),
        });
    }
}

/// Where a restore reads the world's pieces from: its record in the directory, and the record its newest checkpoint's
/// log resumes in, that checkpoint being there; `None` when the store has no record of the world.
fn resumes(store: &impl Store, p: &Place) -> R<Option<(WorldRecord, u64)>> {
    let (lineage, zone) = (&p.world.lineage, p.world.zone);
    let Some(o) = store.get(&WorldRecord::key(lineage, zone))? else {
        return Ok(None);
    };
    let record = WorldRecord::read(&o.bytes)?;
    let Some(o) = store.get(&shipping::pointer_key(lineage, zone))? else {
        return Ok(Some((record, 0)));
    };
    let pointer = shipping::Pointer::read(&o.bytes)?;
    if shipping::fenced(&pointer, &record.takeovers).is_some() {
        return Ok(Some((record, 0)));
    }
    if store.head(&pointer.checkpoint)?.is_none() {
        return refuse("checkpoint-missing", pointer.checkpoint);
    }
    Ok(Some((record, pointer.from)))
}

/// The label of the world's store generation, as its stores last shipped it.
fn shipped_label(m: &Machine, p: &Place) -> R<Option<String>> {
    let all = world_stores(&to_hex(&p.world.lineage))?;
    let Some(e) = all.iter().find(|e| e.name == "generation") else {
        return Ok(None);
    };
    let files = held(m, &object_key(e))?.and_then(|h| h.files.ok());
    let text = files.and_then(|f| String::from_utf8(f.into_iter().next()?.1).ok());
    Ok(text.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()))
}

/// The end of the folder's own log (how many records it has had) and when it was last written; `None` with no log.
#[allow(clippy::type_complexity)]
fn folder_log(dir: &Path) -> R<Option<(u64, Option<SystemTime>)>> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let path = dir.join("log");
    let io = |e: std::io::Error| replica::effects::Refusal {
        name: "io",
        detail: format!("{}: {e}", path.display()),
    };
    if !path.exists() {
        return Ok(None);
    }
    let cut = compact::read_cut(&path)?;
    let mut f = std::fs::File::open(&path).map_err(io)?;
    let written = f.metadata().and_then(|m| m.modified()).ok();
    let mut bytes = Vec::new();
    let read = match cut {
        None => {
            f.read_to_end(&mut bytes).map_err(io)?;
            recover(&bytes)?
        }
        Some(cut) => {
            let mut header = [0; HEADER_LEN];
            f.read_exact(&mut header).map_err(io)?;
            f.seek(SeekFrom::Start(cut.at.offset)).map_err(io)?;
            f.read_to_end(&mut bytes).map_err(io)?;
            match recover_from(&header, &bytes, cut.at)? {
                Some(r) => r,
                None => return refuse("log-cut-bad", format!("{}: its cut", path.display())),
            }
        }
    };
    Ok(Some((read.first + read.records.len() as u64, written)))
}

fn look(m: &Machine, p: &Place, logs: Option<&Bucket>) -> R<Look> {
    let life = life(&m.root, p);
    let log = match logs {
        Some(logs) => log_of(m, p, life, logs)?,
        None => Log::Unasked,
    };
    let mut there = BTreeMap::new();
    for (name, e) in stores(p)? {
        if let Some(o) = held(m, &object_key(&e))? {
            there.insert(name, (o, e.ship_s));
        }
    }
    let kept_all = logs.map(|_| supports(m, p).map_err(|e| e.name));
    // The bucket first, the folder after: a world that ships in between is never taken for one with an older copy
    // without its folder's change being young.
    let (mine, whole) = folder(p)?;
    let token = backup_claim::kept(&p.dir);
    // Without a claim of its own a folder has only its row to go by.
    let elsewhere = p.elsewhere && token.is_none();
    let made = |fork: bool| match (&p.template, fork) {
        (Some(t), _) => format!("made from {t}"),
        (None, true) => "made from a template".into(),
        (None, false) => "seeded".into(),
    };
    // The world as the bucket alone holds it, where this folder is not one to ship from.
    let bucket_alone = |broken: String, log: Log| -> R<Look> {
        // The log was looked at where the folder says it lies; a restore looks where the bucket says.
        let astray =
            p.dir.exists() && supervisor::generation(&p.dir).ok() != Some(shipped_label(m, p)?);
        let kept = match astray {
            true => Err("its generation names another place for the log".into()),
            false => kept(p, &there),
        };
        let states = STORES.map(|(name, _)| {
            let s = match &kept {
                Ok(_) => State::Kept,
                Err(w) => State::Nothing(format!("{broken}; the bucket: {w}")),
            };
            (name, s, 0, 0)
        });
        Ok(Look {
            life,
            elsewhere,
            made: made(kept.as_ref().is_ok_and(|w| w.fork)),
            note: kept.map_or(String::new(), |_| {
                format!("{broken}; the bucket's copy is whole")
            }),
            states: states.into(),
            hashes: BTreeMap::new(),
            log,
            kept: kept_all,
        })
    };
    let whole = match whole {
        Ok(w) => w,
        Err(why) => {
            let broken = match p.dir.exists() {
                false => "its folder is gone".to_owned(),
                true => format!("its folder: {why}"),
            };
            return bucket_alone(broken, log);
        }
    };
    let (mut states, mut hashes) = (Vec::new(), BTreeMap::new());
    for (name, file) in STORES.into_iter().chain([LABEL]) {
        let files = match (mine.get(name), there.get(name)) {
            (Some(files), _) => files,
            (None, None) if name == LABEL.0 => continue,
            (None, Some((h, _))) if name == LABEL.0 => {
                states.push((name, unfit(h, &Files::new()), 0, 0));
                continue;
            }
            _ => {
                return refuse(
                    "folder-lacks",
                    format!("{file}, though the folder is whole"),
                );
            }
        };
        let plain = pack(files);
        let hash = sha256(&plain);
        let state = match there.get(name) {
            None => State::Absent,
            Some((h, ship_s)) => match &h.files {
                Ok(f) if f == files => State::Same,
                Ok(f) if life == Life::Running && young(p, file, files, f, *ship_s) => State::Young,
                _ => unfit(h, files),
            },
        };
        states.push((name, state, plain.len() as u64, files.len()));
        hashes.insert(name, hash);
    }
    let differs = |s: &State| matches!(s, State::Absent | State::Unfit { .. });
    if let Some(token) = token
        && states.iter().any(|s| differs(&s.1))
        && let Some(why) = another(&m.root, p, token)?
    {
        return bucket_alone(format!("its folder: {why}"), log);
    }
    Ok(Look {
        life,
        elsewhere,
        made: made(whole.fork),
        note: whole.note,
        states,
        hashes,
        log,
        kept: kept_all,
    })
}

/// How many of the world's supports the bucket keeps beside the newest, and their bytes. Nothing takes one away, so this
/// is where their growth is seen.
fn supports(m: &Machine, p: &Place) -> R<(usize, u64)> {
    let bucket = Asked(&m.bucket);
    let keys = bucket.list(&backup::Supports::of(&to_hex(&p.world.lineage), None).0)?;
    let mut bytes = 0;
    for k in &keys {
        bytes += bucket.head(k)?.map_or(0, |(len, _)| len);
    }
    Ok((keys.len(), bytes))
}

/// Who else holds the world's claim, if this folder's last one (`token`) is not in force: what a world's own shipper
/// asks before each write ([`backup_claim::holds`]). Such a folder is one the world has left, and ships nothing. A store
/// with no record of the world has nobody else.
fn another(root: &Path, p: &Place, token: Token) -> R<Option<String>> {
    let label = supervisor::generation(&p.dir).or_else(|e| refuse("generation-bad", e))?;
    let store = Asked(Generation::new(log_store(root)?, p.world, label.as_deref()));
    let (lineage, zone) = (&p.world.lineage, p.world.zone);
    let Some(o) = store.get(&WorldRecord::key(lineage, zone))? else {
        return Ok(None);
    };
    WorldRecord::read(&o.bytes)?;
    let Some(me) = Name::new("ops") else {
        return refuse("name", "ops");
    };
    match backup_claim::holds(store, me, lineage, zone, token) {
        Ok(()) => Ok(None),
        Err(e) if e.name == backup_claim::TAKEN => Ok(Some(e.detail)),
        Err(e) => Err(e),
    }
}

/// The bucket's copy as one that is not the folder's.
fn unfit(h: &Held, mine: &Files) -> State {
    State::Unfit {
        etag: h.etag.clone(),
        hash: h.hash(),
        shut: h.files.is_err(),
        lost: h.files.as_ref().map_or(Vec::new(), |f| lost(f, mine)),
    }
}

/// The files of the bucket's copy that the folder lacks (one of a single file has no name for it), but for its entries and
/// the list of those it held: `boot` names the entries, so a whole folder has all it should, and a release may take one
/// away, and that list with them. Of the rest nothing says whether they were taken away or lost.
fn lost(there: &Files, mine: &Files) -> Vec<String> {
    let has = |n: &str| mine.iter().any(|(f, _)| f == n);
    let names = there.iter().map(|(n, _)| n);
    names
        .filter(|n| !n.starts_with("entries/") && *n != backup::ENTRIES_HELD && !has(n))
        .cloned()
        .collect()
}

/// Whether every file in which `a` (the folder's) and `b` (the bucket's) differ was written less than two shipping
/// intervals ago: for one that is gone from the folder, the folder it was in. The world's own folder tells nothing, for
/// a running world writes in it all the time.
fn young(p: &Place, file: &str, a: &Files, b: &Files, ship_s: u64) -> bool {
    let find = |fs: &Files, n: &str| fs.iter().find(|(f, _)| f == n).map(|(_, b)| b.clone());
    let names: BTreeSet<&String> = a.iter().chain(b).map(|(n, _)| n).collect();
    names
        .into_iter()
        .filter(|n| find(a, n) != find(b, n))
        .all(|n| {
            // A store of one file (`file`) has no name for it.
            let mut at = p.dir.join(if n.is_empty() { file } else { n.as_str() });
            while !at.exists() && at != p.dir {
                at.pop();
            }
            if at == p.dir {
                return false;
            }
            let written = std::fs::metadata(&at).and_then(|m| m.modified()).ok();
            let age = written.and_then(age_ms);
            age.is_some_and(|ms| ms < 2_000 * ship_s as i64)
        })
}

/// How long ago `t` was, in milliseconds.
fn age_ms(t: SystemTime) -> Option<i64> {
    let at = t.duration_since(UNIX_EPOCH).ok()?;
    Some(unix_ms() - at.as_millis() as i64)
}

/// Whether the bucket's copies alone are whole, laid out in a folder of their own; else what they lack.
fn kept(p: &Place, there: &BTreeMap<&'static str, (Held, u64)>) -> Result<Whole, String> {
    let mut all = Vec::new();
    for (name, file) in STORES {
        match there.get(name).map(|(h, _)| &h.files) {
            None => return Err(format!("no {file}")),
            Some(Err(_)) => return Err(format!("its {file} does not open")),
            Some(Ok(f)) => all.push((file, f)),
        }
    }
    let d = std::env::temp_dir().join(format!("support-ship-{}-{}", std::process::id(), p.name));
    let _ = std::fs::remove_dir_all(&d);
    let lay = || -> std::io::Result<()> {
        for (file, files) in &all {
            for (f, bytes) in *files {
                let to = d.join(if f.is_empty() { *file } else { f.as_str() });
                std::fs::create_dir_all(to.parent().unwrap_or(&d))?;
                std::fs::write(to, bytes)?;
            }
        }
        Ok(())
    };
    let out = lay()
        .map_err(|e| e.to_string())
        .and_then(|()| whole(&d, &p.name));
    let _ = std::fs::remove_dir_all(&d);
    out
}

/// Writes what `goes` of the world, each copy read back; the look's states then say what the bucket holds.
fn write(m: &Machine, p: &Place, l: &mut Look, goes: &impl Fn(&Look, &State) -> bool) -> R<()> {
    let going: Vec<usize> = (0..l.states.len())
        .filter(|i| goes(l, &l.states[*i].1))
        .collect();
    if going.is_empty() {
        return Ok(());
    }
    // The folder again: what is written is what was looked at, whole, or nothing.
    let (mine, whole) = folder(p)?;
    if let Err(why) = whole {
        return refuse("folder-changed", format!("since the look: {why}"));
    }
    let entries: BTreeMap<&str, Entry> = stores(p)?.into_iter().collect();
    for i in going {
        let (name, state, ..) = &l.states[i];
        let (Some(files), Some(e)) = (mine.get(name), entries.get(name)) else {
            return refuse("folder-changed", format!("since the look: no {name}"));
        };
        let plain = pack(files);
        if l.hashes.get(name) != Some(&sha256(&plain)) {
            return refuse("folder-changed", format!("since the look: {name}"));
        }
        let k = object_key(e);
        let mut old = None;
        let when = match state {
            State::Unfit {
                etag, hash, shut, ..
            } => {
                if !life(&m.root, p).still() {
                    continue;
                }
                old = Some((aside(m, &k, etag, hash, *shut)?, *shut));
                When::Is(etag)
            }
            _ => When::Absent,
        };
        // One that lies there by now is the world's own, or a second run's: read back and compared all the same.
        match m.bucket.put(&k, &m.key.seal(&k, &plain)?, when) {
            Err(e) if e.name != "precondition-failed" => return Err(e),
            _ => {}
        }
        let state = match held(m, &k)? {
            Some(h) if h.files.as_ref().is_ok_and(|f| f == files) => State::Same,
            Some(h) => unfit(&h, files),
            None => State::Absent,
        };
        if matches!(state, State::Same) {
            let bytes = plain.len();
            say(&match old {
                None => format!("shipped {}: {name}, {bytes} bytes", p.name),
                Some((at, shut)) => format!(
                    "replaced {}: {name}, {bytes} bytes; the copy that lay there{} is kept at {at}",
                    p.name,
                    if shut { ", which does not open," } else { "" }
                ),
            });
        }
        l.states[i].1 = state;
    }
    Ok(())
}

/// The bucket's copy under `k` kept under its own hash, and read back, before it is replaced: where. It is kept as it
/// lay, sealed for `k`, so put back there it is the copy again. One that does not open (`shut`) goes by its sealed bytes.
fn aside(m: &Machine, k: &str, etag: &str, hash: &[u8; 32], shut: bool) -> R<String> {
    let to = format!("aside/support-ship/{}/{k}", to_hex(hash));
    let Some(old) = m.bucket.get(k)?.filter(|o| o.etag == etag) else {
        return refuse("bucket-changed", format!("{k} since the look"));
    };
    match m.bucket.put(&to, &old.bytes, When::Absent) {
        Err(e) if e.name != "precondition-failed" => return Err(e),
        _ => {}
    }
    // Sealed again since, the same copy may lie there under other bytes: it is what it holds that counts.
    let there = m.bucket.get(&to)?.map(|o| match shut {
        true => Ok(o.bytes),
        false => m.key.open(k, &o.bytes),
    });
    match there.transpose()? {
        Some(b) if sha256(&b) == *hash => Ok(to),
        _ => refuse("aside-copy-differs", format!("{to} is not the copy of {k}")),
    }
}

/// Why the world does not fit, in the fixed words first; `None` when it does.
fn lacks(l: &Look) -> Option<String> {
    let of = |want: fn(&State) -> bool| -> Vec<&str> {
        let names = l.states.iter().filter(|s| want(&s.1)).map(|s| s.0);
        names
            .map(|n| STORES.iter().find(|s| s.0 == n).map_or(n, |s| s.1))
            .collect()
    };
    if let Some(State::Nothing(why)) = l
        .states
        .iter()
        .map(|s| &s.1)
        .find(|s| matches!(s, State::Nothing(_)))
    {
        return Some(format!("{NOTHING}: {why}"));
    }
    let unfit = of(|s| matches!(s, State::Unfit { .. }));
    let shut = of(|s| matches!(s, State::Unfit { shut: true, .. }));
    let absent = of(|s| matches!(s, State::Absent));
    let mut out = Vec::new();
    if !unfit.is_empty() {
        out.push(format!("{UNFIT}: {}", unfit.join(", ")));
    }
    if !shut.is_empty() {
        out.push(format!("does not open: {}", shut.join(", ")));
    }
    let lost = l.states.iter().find_map(|(name, s, ..)| match s {
        State::Unfit { lost, .. } if !lost.is_empty() => Some((name, lost)),
        _ => None,
    });
    if let Some((name, lost)) = lost {
        let more = lost.len().saturating_sub(3);
        let label = *name == LABEL.0;
        out.push(format!(
            "not replaced, for the bucket's {name} {}{}{} and the folder has not",
            if label {
                "names a place for the log"
            } else {
                "has "
            },
            lost[..lost.len() - more].join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        ));
    }
    if !absent.is_empty() {
        out.push(format!("{ABSENT}: {}", absent.join(", ")));
    }
    (!out.is_empty()).then(|| out.join("; "))
}

fn about(l: &Look) -> String {
    let mut out = format!("{}; {}", l.made, l.life.text());
    if l.states.iter().any(|s| matches!(s.1, State::Young)) {
        out.push_str("; a change of the last minutes is the world's own to ship");
    }
    if !l.note.is_empty() {
        out.push_str(&format!("; {}", l.note));
    }
    match &l.log {
        Log::To(at, Ok(written)) => {
            out.push_str(&format!("; its log to record {at}, all the folder has"));
            if let Some(ms) = written.and_then(age_ms) {
                out.push_str(&format!(", last written {} min ago", ms / 60_000));
            }
        }
        Log::To(at, Err(why)) => out.push_str(&format!("; its log to record {at}; {why}")),
        Log::Missing(why) if lacks(l).is_some() => out.push_str(&format!("; its log: {why}")),
        _ => {}
    }
    match l.kept {
        Some(Ok((n @ 1.., bytes))) => {
            out.push_str(&format!("; its supports kept: {n}, {bytes} bytes"));
        }
        Some(Err(why)) => out.push_str(&format!("; its supports kept: not counted ({why})")),
        _ => {}
    }
    out
}
