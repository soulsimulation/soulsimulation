//! `ops support-ship [--check]` (#9580): puts what a restore needs of a world beside its log, and what may lie only on
//! this machine, into the backup bucket: its support, its `facts.json` and its `world.json`, sealed and named as the
//! world's own shipper names them ([`backup::object_key`]), so `ops world-restore` finds them there. For worlds that do
//! not start by themselves (archived, asleep) or were never started by a build that ships its support. Runbook:
//! `v2/docs/runbook/restore-stores.md` ("Every world's support in the bucket").
//!
//! ```text
//! ops support-ship [--check] [--in-release] [--most-mb <n>] [--world <instance>]...
//! ```
//!
//! - **`--check`** writes nothing. One line a world on stdout: `fits <instance>: ...`, `missing <instance>: <why>` or
//!   `unread <instance>: <why>`. A `missing` line's why begins with one of [`ABSENT`], [`UNFIT`] or [`NOTHING`]: the
//!   last is a world whose folder is gone or broken and of which the bucket holds no whole copy either, so nothing is
//!   left to ship. Without `--check` the same lines follow what was written.
//! - **Exit:** 0 every world fits, 1 some are missing, 2 wrong use, 3 it could not ask (a setting, the bucket or the
//!   world list; one world that could not be read is enough), or it refused (below).
//! - **It writes only where nothing lies** (create-only, then read back and compared), so it never replaces a world's
//!   own copy and a second run beside it changes nothing. Only with `--in-release` is a copy that differs from the
//!   folder replaced, for a release changes the entries of a world it does not start: only where the world does not run
//!   and this folder is the one that last claimed it ([`another`]), its folder is whole, and the bucket's copy has first been put aside (`aside/support-ship/<its hash>/<its key>`) and
//!   read back. Nothing is ever deleted, and no world is stopped, started or locked.
//! - **By hand it refuses while a release runs:** a `release.sh` that moves, places or rolls back ([`STEPS`]), or a
//!   world with entries a release has staged (`entries.next`, `entries.swapping`). `--in-release` is the release's own call.
//! - It says how many files and bytes would go before it writes any, and refuses when that is over `--most-mb`
//!   ([`MOST_MB`]).
//!
//! **How a copy is compared:** SHA-256 of the store's whole copy as the world's shipper packs it ([`backup::pack`]: every
//! file's path and bytes), the folder's against the bucket's, opened. A copy older than the folder therefore never
//! fits. One exception: a running world ships a change by itself within its interval ([`Entry::ship_s`]), so a file that
//! differs and is younger than two intervals does not count.
//!
//! **Whether a folder is whole** ([`whole`]): `boot` names the facts, the entries and the rest by hash. A fork's must hold
//! to the letter, as at its start ([`worldd::boot::fork_fits`]). A seeded world's `boot` is not written again when a
//! release changes entries, so there the facts must be `boot`'s, every file it names must be there, and every entry must
//! read as one: a changed entry that still reads is not told from a damaged one, and the line says how many differ. A
//! folder whose restore was cut off ([`backup::finished`]) is never whole.
//!
//! The settings are the world's own: `$WORLDS_ROOT` (default `/var/lib/souls/worlds`), `$SOULS_BACKUP_URL`,
//! `$SOULS_BACKUP_KEY_FILE` and, for the world list, the directory's store (`DIRECTORY_STORE_*`, else the folder
//! `$WORLDS_ROOT/directory`).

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
use directoryd::directory::store::{Store, When};
use replica::durability::Token;
use replica::encode::{Name, Value, decode, to_hex};
use replica::ids::sha256;
use replica::rules::json::{self, Value as Json};
use supervisor::World;
use supervisor::bucket::Generation;
use worldd::backup_claim;

/// A `missing` line's first words, fixed: a release's own check reads them.
pub const ABSENT: &str = "not in the bucket";
pub const UNFIT: &str = "there but does not fit";
pub const NOTHING: &str = "nothing left to ship";

/// The most that is sent without `--most-mb`, in MB (10^6 bytes).
pub const MOST_MB: u64 = 1_000;

/// The world's stores this ships, by their names in the list, and the file each is of.
const STORES: [(&str, &str); 3] = [
    ("support", "support"),
    ("facts", "facts.json"),
    ("world-json", "world.json"),
];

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
    /// The bucket's copy is another one: its ETag, its sealed bytes' hash and its own.
    Unfit {
        etag: String,
        hash: [u8; 32],
    },
    Nothing(String),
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
}

struct Machine {
    root: PathBuf,
    bucket: Bucket,
    key: Key,
    read: AtomicU64,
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
        root,
    };
    let places = places(&machine.root, &args.only)?;
    let t0 = now();
    let looks = each(&places, |p| look(&machine, p));

    // What would go, said before anything does.
    let goes = |l: &Look, s: &State| match s {
        State::Absent => true,
        State::Unfit { .. } => args.in_release && l.life.still() && !l.elsewhere,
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
    let (mut fit, mut missing, mut unread) = (0, 0, 0);
    for (p, l) in places.iter().zip(&looks) {
        match l {
            Err(e) => {
                unread += 1;
                say(&format!("unread {}: {}: {}", p.name, e.name, e.detail));
            }
            Ok(l) => match lacks(l) {
                Some(why) => {
                    missing += 1;
                    say(&format!("missing {}: {why} ({})", p.name, about(l)));
                }
                None => {
                    fit += 1;
                    say(&format!("fits {}: ({})", p.name, about(l)));
                }
            },
        }
    }
    say(&format!(
        "support-ship: {} worlds: {fit} fit, {missing} missing, {unread} unread; {} bytes read from the bucket in {} ms",
        places.len(),
        machine.read.load(Ordering::Relaxed),
        ms_since(t0)
    ));
    Ok(match (unread, missing) {
        (0, 0) => 0,
        (0, _) => 1,
        _ => 3,
    })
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

/// Every world of this machine: its folders, and the rows of the world list whose folder is gone. A row placed on
/// another machine is that machine's to look at.
fn places(root: &Path, only: &BTreeSet<String>) -> R<Vec<Place>> {
    let list = match S3::from_env() {
        Some(s) => s?.get("world-list")?,
        None => Folder::new(root.join("directory")).get("world-list")?,
    };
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
    for (name, r) in by_name {
        if r.get("machine").and_then(Json::str).is_none() {
            let dir = root.join("worlds").join(&name);
            out.push(place(&name, dir, Some(r))?);
        }
    }
    if let Some(w) = only.iter().find(|w| !out.iter().any(|p| p.name == **w)) {
        return refuse(
            "support-ship-world",
            format!("no world {w} on this machine"),
        );
    }
    out.retain(|p| only.is_empty() || only.contains(&p.name));
    Ok(out)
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
    for (name, _) in STORES {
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
        let before = read()?;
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
        if now != boot {
            return Err("a file boot names differs".into());
        }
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

/// The bucket's object under `k`: its ETag and its opened files. A call that finds the bucket out of reach is made
/// again, twice.
fn held(m: &Machine, k: &str) -> R<Option<(String, Files)>> {
    let mut tries = 0;
    let o = loop {
        match m.bucket.get(k) {
            Err(e) if e.name == "store-unreachable" && tries < 2 => {
                tries += 1;
                std::thread::sleep(Duration::from_secs(tries));
            }
            o => break o?,
        }
    };
    let Some(o) = o else { return Ok(None) };
    m.read.fetch_add(o.bytes.len() as u64, Ordering::Relaxed);
    Ok(Some((o.etag, unpack(&m.key.open(k, &o.bytes)?)?)))
}

fn look(m: &Machine, p: &Place) -> R<Look> {
    let life = life(&m.root, p);
    let mut there = BTreeMap::new();
    for (name, e) in stores(p)? {
        if let Some(o) = held(m, &object_key(&e))? {
            there.insert(name, (o, e.ship_s));
        }
    }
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
    let bucket_alone = |broken: String| -> R<Look> {
        let kept = kept(p, &there);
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
        })
    };
    let whole = match whole {
        Ok(w) => w,
        Err(_) if !p.dir.exists() => return bucket_alone("its folder is gone".into()),
        Err(why) => return bucket_alone(format!("its folder: {why}")),
    };
    let (mut states, mut hashes) = (Vec::new(), BTreeMap::new());
    for (name, file) in STORES {
        let Some(files) = mine.get(name) else {
            return refuse(
                "folder-lacks",
                format!("{file}, though the folder is whole"),
            );
        };
        let plain = pack(files);
        let hash = sha256(&plain);
        let state = match there.get(name) {
            None => State::Absent,
            Some(((_, f), _)) if f == files => State::Same,
            Some(((_, f), ship_s)) if life == Life::Running && young(p, files, f, *ship_s) => {
                State::Young
            }
            Some(((etag, f), _)) => State::Unfit {
                etag: etag.clone(),
                hash: sha256(&pack(f)),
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
        return bucket_alone(format!("its folder: {why}"));
    }
    Ok(Look {
        life,
        elsewhere,
        made: made(whole.fork),
        note: whole.note,
        states,
        hashes,
    })
}

/// Who else holds the world's claim, if this folder's last one (`token`) is not in force: what a world's own shipper
/// asks before each write ([`backup_claim::holds`]). Such a folder is one the world has left, and ships nothing.
fn another(root: &Path, p: &Place, token: Token) -> R<Option<String>> {
    fn asked<S: Store>(store: S, p: &Place, token: Token) -> R<()> {
        let label = supervisor::generation(&p.dir).or_else(|e| refuse("generation-bad", e))?;
        let store = Generation::new(store, p.world, label.as_deref());
        let Some(me) = Name::new("ops") else {
            return refuse("name", "ops");
        };
        backup_claim::holds(store, me, &p.world.lineage, p.world.zone, token)
    }
    let held = match S3::from_env() {
        Some(s) => asked(s?, p, token),
        None => asked(Folder::new(root.join("directory")), p, token),
    };
    match held {
        Ok(()) => Ok(None),
        Err(e) if e.name == backup_claim::TAKEN => Ok(Some(e.detail)),
        Err(e) => Err(e),
    }
}

/// Whether every file in which `a` (the folder's) and `b` (the bucket's) differ was written less than two shipping
/// intervals ago: for one that is gone from the folder, the folder it was in.
fn young(p: &Place, a: &Files, b: &Files, ship_s: u64) -> bool {
    let find = |fs: &Files, n: &str| fs.iter().find(|(f, _)| f == n).map(|(_, b)| b.clone());
    let names: BTreeSet<&String> = a.iter().chain(b).map(|(n, _)| n).collect();
    names
        .into_iter()
        .filter(|n| find(a, n) != find(b, n))
        .all(|n| {
            let mut at = p.dir.join(n);
            while !at.exists() && at != p.dir {
                at.pop();
            }
            let age = std::fs::metadata(&at)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|t| unix_ms() - t.as_millis() as i64);
            age.is_some_and(|ms| ms < 2_000 * ship_s as i64)
        })
}

/// Whether the bucket's copies alone are whole, laid out in a folder of their own; else what they lack.
fn kept(
    p: &Place,
    there: &BTreeMap<&'static str, ((String, Files), u64)>,
) -> Result<Whole, String> {
    for (name, file) in STORES {
        if !there.contains_key(name) {
            return Err(format!("no {file}"));
        }
    }
    let d = std::env::temp_dir().join(format!("support-ship-{}-{}", std::process::id(), p.name));
    let _ = std::fs::remove_dir_all(&d);
    let lay = || -> std::io::Result<()> {
        for (name, file) in STORES {
            for (f, bytes) in there.get(name).map_or(&[][..], |((_, f), _)| f) {
                let to = d.join(if f.is_empty() { file } else { f });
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
        let when = match state {
            State::Unfit { etag, hash } => {
                if !life(&m.root, p).still() {
                    continue;
                }
                aside(m, &k, etag, hash)?;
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
            Some((_, f)) if f == *files => State::Same,
            Some((etag, f)) => State::Unfit {
                etag,
                hash: sha256(&pack(&f)),
            },
            None => State::Absent,
        };
        if matches!(state, State::Same) {
            say(&format!(
                "shipped {}: {name}, {} bytes",
                p.name,
                plain.len()
            ));
        }
        l.states[i].1 = state;
    }
    Ok(())
}

/// The bucket's copy under `k` kept under its own hash, and read back, before it is replaced.
fn aside(m: &Machine, k: &str, etag: &str, hash: &[u8; 32]) -> R<()> {
    let to = format!("aside/support-ship/{}/{k}", to_hex(hash));
    let Some(old) = m.bucket.get(k)?.filter(|o| o.etag == etag) else {
        return refuse("bucket-changed", format!("{k} since the look"));
    };
    match m.bucket.put(&to, &old.bytes, When::Absent) {
        Err(e) if e.name != "precondition-failed" => return Err(e),
        _ => {}
    }
    // Sealed again since, the same copy may lie there under other bytes: it is what it holds that counts.
    let there = m.bucket.get(&to)?.map(|o| m.key.open(k, &o.bytes));
    match there.transpose()? {
        Some(plain) if sha256(&plain) == *hash => Ok(()),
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
    let absent = of(|s| matches!(s, State::Absent));
    match (unfit.is_empty(), absent.is_empty()) {
        (true, true) => None,
        (true, false) => Some(format!("{ABSENT}: {}", absent.join(", "))),
        (false, true) => Some(format!("{UNFIT}: {}", unfit.join(", "))),
        (false, false) => Some(format!(
            "{UNFIT}: {}; {ABSENT}: {}",
            unfit.join(", "),
            absent.join(", ")
        )),
    }
}

fn about(l: &Look) -> String {
    let mut out = format!("{}; {}", l.made, l.life.text());
    if l.states.iter().any(|s| matches!(s.1, State::Young)) {
        out.push_str("; a change of the last minutes is the world's own to ship");
    }
    if !l.note.is_empty() {
        out.push_str(&format!("; {}", l.note));
    }
    out
}
