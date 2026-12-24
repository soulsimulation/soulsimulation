//! Engine v2 O20 (#2812): what is not in the log is backed up and comes back. Runbook:
//! `v2/docs/runbook/restore-stores.md`.
//!
//! - **The list** is `v2/tools/ops/stores.json`: each store a machine keeps outside a world's log, its path under the
//!   machine's data folder (`<world>` for each world's folder), its kind, how it is copied and how often it ships. A
//!   task that adds a store adds a line; [`unlisted`] names any file in a data folder no line covers, and the test in
//!   `tests/stores.rs` fails on it. The log and its checkpoints are listed as `o3`: O3 ships them, not this.
//! - **A copy is consistent:** an SQLite store by SQLite's online backup, never a file copy, through its owner when the
//!   owner holds it exclusively (the account store, `owner-backup`); a file written whole and renamed (`file`) as it
//!   is; the text store in the order that keeps it whole (`text`, then its uploads, then its removal list); an
//!   append-only file (`append`) as it is, the longer copy winning at a restore.
//! - **A store ships when it changes, at most every `ship_s` seconds**, to the world's bucket beside O3's `part/`
//!   pieces ([`object_key`]), sealed (AES-256-GCM) under a key derived from the recovery passphrase, which is kept off
//!   the machine (`BACKUP_RECOVERY_PASSWORD`). The bucket keeps the newest copy of each store, and beside it every support
//!   a world has had ([`Supports`]).
//! - **A damaged file is never saved over a whole copy** where its owner can tell ([`Mend`]): what is written in its place
//!   is mended from the copy saved last, or nothing is written and the store is behind.
//! - **Restoring** writes each copy back to its path and then opens the text store, which finishes every erasure its
//!   removal list names (K16 rule 6): words erased before the loss stay erased whatever copy of the words came back.
//!   The restore is the `backup` crate's (`v2/tools/ops/backup`); the list, the seal and the shipper are here, so the
//!   programs that own the stores run the shipper themselves (O20b, #3523): the directory ([`run`] in `directoryd`'s
//!   `main`) and each world (`worldd serve`).
//! - **The bucket** is the one `SOULS_BACKUP_URL` names ([`Bucket::from_env`]): the offsite bucket in the form of the
//!   repository's `BACKUP_OFFSITE_URL` (`s3:https://<host>/<bucket>[/<prefix>]`, or the same without `s3:`), its keys
//!   in `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` as the host's backup settings hold them; or `folder:<path>`, a
//!   folder standing in for it on one machine. With none set, a program ships nothing and says so once at start.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use crate::directory::folder::Folder;
use crate::directory::s3::S3;
use crate::directory::store::{Object, R, Store, Tag, When, refuse};
use replica::effects::Refusal;
use replica::encode::{from_hex, to_hex};
use replica::ids::sha256;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};

/// The list, as checked in.
pub const LIST: &str = include_str!("../../../tools/ops/stores.json");
/// Every copy's key starts with this ([`object_key`]).
pub const PREFIX: &str = "store/";
/// A world's folder in a path.
pub const WORLD: &str = "<world>";
/// The loss bar (#2812): at most five minutes of writes lost.
pub const LOSS_BAR_S: u64 = 300;

pub fn io<T>(what: &Path, r: std::io::Result<T>) -> R<T> {
    r.or_else(|e| refuse("io", format!("{}: {e}", what.display())))
}

// --- The list -----------------------------------------------------------------------------------------------------

/// How a store is copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copy {
    /// SQLite's online backup through the owning program (it holds the file exclusively).
    OwnerBackup,
    /// SQLite's online backup from a connection of the backup's own.
    SqliteBackup,
    /// A file written whole and renamed into place: read as it is.
    File,
    /// An append-only file: read as it is; at a restore the longer of two copies wins.
    Append,
    /// Every file of a folder.
    Files,
    /// K16's text store: `text`, then `uploads/`, then `removed`.
    TextStore,
    /// A world's support (#9580): the path is its `boot`, and the copy is `boot` with every file of [`SUPPORT`]
    /// beside it, read together, so a restore never gets a `boot` from one moment and its entries from another.
    Support,
    /// The same copy kept under a name of its own each time it has changed ([`Supports`]); never a store to restore.
    Supports,
    /// The log and its checkpoints: O3 ships them, not this.
    O3,
}

/// What a world's start reads beside its log, its `facts.json` and its `world.json` (which are stores of their own,
/// #7797): files and folders in the world's folder, written when the world is made (a fork of its template, or a
/// seed) and by a release's move. [`Copy::Support`] ships those that are there as one copy.
pub const SUPPORT: [&str; 15] = [
    "boot",
    "header.kinds",
    "world.kinds",
    "facts.courses",
    "bodies.json",
    "births.json",
    "entry.json",
    "moves.json",
    "stock.json",
    "library",
    "entries",
    ENTRIES_HELD,
    ENTRIES_MADE,
    ENTRIES_SHOWN,
    "hatches",
];

/// The list of the kinds a world keeps its own entry of, and why (#7412): `boot` does not name it, and a rollback takes
/// it away.
pub const ENTRIES_HELD: &str = "entries.held";
/// What each kind the world has had keeps from view, as its entry writes it (`worldd::closed::kept`): every start writes
/// it, so what was hidden stays hidden.
pub const ENTRIES_SHOWN: &str = "entries.shown";

/// In a world made from a template, once a release has changed an entry it was made with (#10234): that entry as it
/// was, and the hash of what stands in its place (`worldd::boot`'s, which its start checks by).
pub const ENTRIES_MADE: &str = "entries.made";

impl Copy {
    fn parse(s: &str) -> Option<Copy> {
        Some(match s {
            "owner-backup" => Copy::OwnerBackup,
            "sqlite-backup" => Copy::SqliteBackup,
            "file" => Copy::File,
            "append" => Copy::Append,
            "files" => Copy::Files,
            "text-store" => Copy::TextStore,
            "support" => Copy::Support,
            "supports" => Copy::Supports,
            "o3" => Copy::O3,
            _ => return None,
        })
    }
}

/// One line of the list.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub owner: String,
    /// Under the machine's data folder; a folder ends in `/`; `<world>` stands for each world's name.
    pub path: String,
    pub kind: String,
    pub copy: Copy,
    /// At most this often, when it changed.
    pub ship_s: u64,
}

/// Reads the list; refuses a line without a name, an owner, a path, a kind or a known copy.
pub fn list(text: &str) -> R<Vec<Entry>> {
    let v: serde_json::Value =
        serde_json::from_str(text).or_else(|e| refuse("stores-list", e.to_string()))?;
    let Some(rows) = v.get("stores").and_then(|s| s.as_array()) else {
        return refuse("stores-list", "no `stores` array");
    };
    let mut out = Vec::new();
    for row in rows {
        let s = |k: &str| row.get(k).and_then(|x| x.as_str()).map(str::to_owned);
        let (Some(name), Some(owner), Some(path), Some(kind), Some(copy)) =
            (s("name"), s("owner"), s("path"), s("kind"), s("copy"))
        else {
            return refuse(
                "stores-list",
                format!("a line needs name, owner, path, kind and copy: {row}"),
            );
        };
        let Some(copy) = Copy::parse(&copy) else {
            return refuse("stores-list", format!("{name}: unknown copy {copy}"));
        };
        let ship_s = row.get("ship_s").and_then(|x| x.as_u64()).unwrap_or(0);
        if copy != Copy::O3 && !(1..=LOSS_BAR_S).contains(&ship_s) {
            return refuse(
                "stores-list",
                format!("{name}: ship_s is 1 to {LOSS_BAR_S}"),
            );
        }
        out.push(Entry {
            name,
            owner,
            path,
            kind,
            copy,
            ship_s,
        });
    }
    Ok(out)
}

/// The checked-in list.
pub fn checked_in() -> R<Vec<Entry>> {
    list(LIST)
}

/// The list's lines for these worlds: `<world>` filled in, one line per world; O3's left out.
pub fn resolve(list: &[Entry], worlds: &[&str]) -> Vec<Entry> {
    let mut out = Vec::new();
    for e in list.iter().filter(|e| e.copy != Copy::O3) {
        if e.path.contains(WORLD) {
            for w in worlds {
                out.push(Entry {
                    path: e.path.replace(WORLD, w),
                    ..e.clone()
                });
            }
        } else {
            out.push(e.clone());
        }
    }
    out
}

/// Every file under `root` that no line of `list` covers (paths relative to `root`, sorted). A folder line covers
/// what is under it; an SQLite line its `-wal`, `-shm` and `-journal` files too.
pub fn unlisted(root: &Path, list: &[Entry]) -> R<Vec<String>> {
    let covers = |pattern: &str, sqlite: bool, file: &str| {
        let (p, f): (Vec<&str>, Vec<&str>) =
            (pattern.split('/').collect(), file.split('/').collect());
        let folder = pattern.ends_with('/');
        let p = if folder { &p[..p.len() - 1] } else { &p[..] };
        if f.len() < p.len() || (!folder && f.len() != p.len()) {
            return false;
        }
        p.iter().zip(&f).enumerate().all(|(i, (a, b))| {
            *a == WORLD
                || a == b
                || (!folder
                    && sqlite
                    && i == p.len() - 1
                    && ["-wal", "-shm", "-journal"]
                        .iter()
                        .any(|s| b.strip_prefix(*a) == Some(s)))
        })
    };
    let mut files: Vec<String> = listing(root, "")?.into_iter().map(|(f, _)| f).collect();
    files.retain(|f| !list.iter().any(|e| covers(&e.path, e.kind == "sqlite", f)));
    Ok(files)
}

/// What is at `path`, or `None` when nothing is. Any other answer is a refusal: a path that cannot be read is not one
/// that is not there.
fn there(path: &Path) -> R<Option<std::fs::Metadata>> {
    match std::fs::metadata(path) {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => refuse("io", format!("{}: {e}", path.display())),
    }
}

/// A file as a listing found it: its length, when it was last written, and which file it is (its inode). The clock of a
/// file system moves in steps of some milliseconds, so a file replaced by one of its length within a step has its length
/// and time too. The stores listed here write a file whole beside its place and rename it, or append to it.
type Stamp = (u64, Option<std::time::SystemTime>, u64);

/// Every file at or under `root/name`, in order, by its path under `root`. Nothing there lists nothing; a folder that
/// cannot be read refuses, for it would otherwise pass for an empty one.
fn listing(root: &Path, name: &str) -> R<Vec<(String, Stamp)>> {
    use std::os::unix::fs::MetadataExt;
    fn walk(root: &Path, at: &Path, out: &mut Vec<(String, Stamp)>) -> R<()> {
        let Some(m) = there(at)? else { return Ok(()) };
        if !m.is_dir() {
            if let Ok(rel) = at.strip_prefix(root) {
                let stamp = (m.len(), m.modified().ok(), m.ino());
                out.push((rel.to_string_lossy().into_owned(), stamp));
            }
            return Ok(());
        }
        let entries = match std::fs::read_dir(at) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return refuse("io", format!("{}: {e}", at.display())),
        };
        for e in entries {
            walk(root, &io(at, e)?.path(), out)?;
        }
        Ok(())
    }
    let mut out = Vec::new();
    let at = if name.is_empty() {
        root.to_path_buf()
    } else {
        root.join(name)
    };
    walk(root, &at, &mut out)?;
    out.sort();
    Ok(out)
}

/// How often a copy of several files is begun again when one of them changes meanwhile.
const STEADY_TRIES: usize = 3;

/// The files `list` names under `root`, read together: listed before and after, and taken only when both lists are the
/// same. A file moved, replaced or cut while the others are read never leaves a copy without it, or of two moments.
fn steady(root: &Path, list: impl Fn() -> R<Vec<(String, Stamp)>>) -> R<Files> {
    for _ in 0..STEADY_TRIES {
        let before = list()?;
        let mut out = Vec::new();
        for (f, _) in &before {
            if let Some(b) = read_if(&root.join(f))? {
                out.push((f.clone(), b));
            }
        }
        if out.len() == before.len() && list()? == before {
            return Ok(out);
        }
    }
    refuse(
        "store-changing",
        format!(
            "{}: its files changed during each of {STEADY_TRIES} copies",
            root.display()
        ),
    )
}

// --- Sealing ------------------------------------------------------------------------------------------------------

/// The key every copy is sealed with, derived from the recovery passphrase. The passphrase is kept off the machine
/// (the maintainer's password manager and the repository secret `BACKUP_RECOVERY_PASSWORD`).
pub struct Key(LessSafeKey);

const MAGIC: &[u8; 4] = b"SB1\n";
const ROUNDS: u32 = 100_000;

impl Key {
    pub fn from_passphrase(passphrase: &[u8]) -> R<Key> {
        if passphrase.len() < 16 {
            return refuse("backup-key", "the passphrase has at least 16 bytes");
        }
        let mut k = [0u8; 32];
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(ROUNDS).unwrap_or(NonZeroU32::MIN),
            b"souls/backup/1",
            passphrase,
            &mut k,
        );
        let k = UnboundKey::new(&AES_256_GCM, &k).or_else(|_| refuse("backup-key", "aes"))?;
        Ok(Key(LessSafeKey::new(k)))
    }

    /// The key from the file `SOULS_BACKUP_KEY_FILE` names (its first line), if it is set.
    pub fn from_env() -> Option<R<Key>> {
        let path = std::env::var_os("SOULS_BACKUP_KEY_FILE")?;
        Some(
            io(Path::new(&path), std::fs::read_to_string(&path))
                .and_then(|t| Key::from_passphrase(t.lines().next().unwrap_or("").as_bytes())),
        )
    }

    /// `bytes` sealed for `key` (the object's key is bound in, so a copy cannot be put back under another store).
    pub fn seal(&self, key: &str, bytes: &[u8]) -> R<Vec<u8>> {
        let mut n = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut n)
            .or_else(|_| refuse("backup-key", "no random nonce"))?;
        let mut body = bytes.to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(n),
                Aad::from(key.as_bytes()),
                &mut body,
            )
            .or_else(|_| refuse("backup-key", "seal"))?;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&n);
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// The bytes sealed under `key`, or `backup-sealed` when the key or the bytes are not the ones sealed.
    pub fn open(&self, key: &str, sealed: &[u8]) -> R<Vec<u8>> {
        let Some(rest) = sealed.strip_prefix(MAGIC.as_slice()) else {
            return refuse("backup-sealed", format!("{key}: not a sealed copy"));
        };
        if rest.len() < NONCE_LEN {
            return refuse("backup-sealed", format!("{key}: short"));
        }
        let (n, body) = rest.split_at(NONCE_LEN);
        let mut body = body.to_vec();
        let mut nonce = [0u8; NONCE_LEN];
        nonce.copy_from_slice(n);
        let plain = self
            .0
            .open_in_place(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(key.as_bytes()),
                &mut body,
            )
            .or_else(|_| {
                refuse(
                    "backup-sealed",
                    format!("{key}: the key or the bytes are not the ones sealed"),
                )
            })?;
        Ok(plain.to_vec())
    }
}

// --- Copies -------------------------------------------------------------------------------------------------------

/// A copy: each file's path under the store's own path (`""` for a store that is one file) and its bytes.
pub type Files = Vec<(String, Vec<u8>)>;

/// The owning program's copy of a store held exclusively: writes a consistent copy to the path given.
pub type Hook = Box<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// A copy as one run of bytes, before it is sealed: what a shipper compares and [`unpack`] reads.
pub fn pack(files: &Files) -> Vec<u8> {
    let mut out = Vec::new();
    for (p, b) in files {
        out.extend_from_slice(&(p.len() as u32).to_be_bytes());
        out.extend_from_slice(p.as_bytes());
        out.extend_from_slice(&(b.len() as u64).to_be_bytes());
        out.extend_from_slice(b);
    }
    out
}

pub fn unpack(mut bytes: &[u8]) -> R<Files> {
    let mut out = Vec::new();
    let take = |b: &mut &[u8], n: usize| -> R<Vec<u8>> {
        if b.len() < n {
            return refuse("backup-sealed", "a copy cut short");
        }
        let (h, t) = b.split_at(n);
        *b = t;
        Ok(h.to_vec())
    };
    while !bytes.is_empty() {
        let n = u32::from_be_bytes(take(&mut bytes, 4)?.try_into().unwrap_or([0; 4])) as usize;
        let p = String::from_utf8(take(&mut bytes, n)?)
            .or_else(|_| refuse("backup-sealed", "a path"))?;
        if p.split('/').any(|s| s == "..") || p.starts_with('/') {
            return refuse("backup-sealed", format!("a path outside its store: {p}"));
        }
        let n = u64::from_be_bytes(take(&mut bytes, 8)?.try_into().unwrap_or([0; 8])) as usize;
        out.push((p, take(&mut bytes, n)?));
    }
    Ok(out)
}

pub fn read_if(path: &Path) -> R<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => refuse("io", format!("{}: {e}", path.display())),
    }
}

fn sqlite_backup(from: &Path, to: &Path) -> R<()> {
    let fail =
        |e: rusqlite::Error| refuse::<()>("sqlite-backup", format!("{}: {e}", from.display()));
    let src = match rusqlite::Connection::open_with_flags(
        from,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) {
        Ok(c) => c,
        Err(e) => return fail(e),
    };
    let mut dst = match rusqlite::Connection::open(to) {
        Ok(c) => c,
        Err(e) => return fail(e),
    };
    let b = match rusqlite::backup::Backup::new(&src, &mut dst) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    b.run_to_completion(256, std::time::Duration::ZERO, None)
        .or_else(fail)
}

/// The mark in a world's folder that a restore has begun and not finished (`ops world-restore`): written first, taken
/// away last, once every file is on the disk. A folder with it may lack any of its files. The restore holds its lock.
pub const UNFINISHED: &str = "restore-unfinished";

/// Refuses, by the mark's name, a folder whose restore has not ended: it is not restored from, not served and not shipped.
/// The refusal says which case it is and what to do then, and never to empty or delete the folder: a program from before
/// the mark may have started a world in it.
pub fn finished(dir: &Path) -> R<()> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match std::fs::symlink_metadata(dir.join(UNFINISHED)) {
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => Ok(()),
        Err(e) => refuse("io", format!("{}: {e}", dir.display())),
        Ok(_) => refuse(
            UNFINISHED,
            format!("{}: {}", dir.display(), unfinished(dir)),
        ),
    }
}

/// How a folder with the mark stands, by what can be seen in it, and what to do: the restore holds the mark's lock while
/// it runs, a served world its log's, and a world that ran left files that no restore writes.
fn unfinished(dir: &Path) -> String {
    let held = |f: &str| {
        std::fs::File::open(dir.join(f))
            .is_ok_and(|f| matches!(f.try_lock_shared(), Err(std::fs::TryLockError::WouldBlock)))
    };
    if held(UNFINISHED) {
        return "a restore is writing into this folder now. Wait for it to end".into();
    }
    let cut = "a restore into this folder was cut off, so it may lack files";
    let keep = "Keep this folder: it may hold hours that are nowhere else. Move what is in it aside only when somebody \
                has compared the two";
    if held("log") {
        return format!(
            "{cut}, and a world is running in it. Stop that world, so that it ships its last hours, and then restore \
             into a new, empty folder. {keep}"
        );
    }
    let others = not_restored(dir);
    if others.is_empty() {
        return format!(
            "{cut}. Restore again into a new, empty folder, and leave this one as it is until the world runs from the \
             new one"
        );
    }
    format!(
        "{cut}, and a world seems to have run in it since (no restore writes {}). Restore again into a new, empty \
         folder. {keep}",
        others.join(", ")
    )
}

/// The names in a world's folder that `ops world-restore` never writes.
fn not_restored(dir: &Path) -> Vec<String> {
    let mut known: Vec<String> = [UNFINISHED, "header", "log.cut"].map(str::to_owned).into();
    known.extend(SUPPORT.map(str::to_owned));
    for e in checked_in().unwrap_or_default() {
        if let Some(p) = e.path.strip_prefix("worlds/<world>/") {
            known.extend(p.split('/').next().map(str::to_owned));
        }
    }
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !known.contains(n) && !n.ends_with(".restoring"))
        .collect();
    out.sort();
    out
}

/// A consistent copy of `e` (its path under `root`), or `None` when the store is not there yet. Refused in a folder
/// whose restore was cut off ([`finished`]).
pub fn copy(
    root: &Path,
    e: &Entry,
    hooks: &BTreeMap<String, Hook>,
    staging: &Path,
) -> R<Option<Files>> {
    finished(root)?;
    let at = root.join(&e.path);
    let one = |b: Option<Vec<u8>>| b.map(|b| vec![(String::new(), b)]);
    match e.copy {
        Copy::O3 => Ok(None),
        Copy::File | Copy::Append => Ok(one(read_if(&at)?)),
        Copy::OwnerBackup | Copy::SqliteBackup => {
            if e.copy == Copy::SqliteBackup && there(&at)?.is_none() {
                return Ok(None);
            }
            io(staging, std::fs::create_dir_all(staging))?;
            let tmp = staging.join(format!("{}.copy", e.name));
            let _ = std::fs::remove_file(&tmp);
            if e.copy == Copy::OwnerBackup {
                let Some(hook) = hooks.get(&e.name) else {
                    return Ok(None);
                };
                hook(&tmp).or_else(|why| refuse("owner-backup", format!("{}: {why}", e.name)))?;
            } else {
                sqlite_backup(&at, &tmp)?;
            }
            let b = io(&tmp, std::fs::read(&tmp))?;
            let _ = std::fs::remove_file(&tmp);
            Ok(one(Some(b)))
        }
        Copy::Files => {
            if !there(&at)?.is_some_and(|m| m.is_dir()) {
                return Ok(None);
            }
            Ok(Some(steady(&at, || listing(&at, ""))?))
        }
        Copy::Support | Copy::Supports => {
            // No `boot`, no copy: a folder that is not yet a world's, or a world from before boots.
            if !there(&at)?.is_some_and(|m| m.is_file()) {
                return Ok(None);
            }
            let dir = at.parent().unwrap_or(root);
            let list = || {
                let mut out = Vec::new();
                for name in SUPPORT {
                    out.extend(listing(dir, name)?);
                }
                Ok(out)
            };
            Ok(Some(steady(dir, list)?))
        }
        Copy::TextStore => {
            // `text` first: every record in the copy then has its upload (synced and renamed before its record is
            // queued) unless the upload was erased since, and the removal list read last names every such erasure.
            let Some(text) = read_if(&at.join("text"))? else {
                return Ok(None);
            };
            let mut out = vec![("text".to_owned(), text)];
            for (f, _) in listing(&at, "uploads")? {
                // Gone since the listing: erased, and the removal list says so.
                if !f.ends_with(".incoming")
                    && let Some(b) = read_if(&at.join(&f))?
                {
                    out.push((f, b));
                }
            }
            out.push((
                "removed".to_owned(),
                read_if(&at.join("removed"))?.unwrap_or_default(),
            ));
            Ok(Some(out))
        }
    }
}

// --- Shipping -----------------------------------------------------------------------------------------------------

/// One store shipped.
#[derive(Clone, Debug)]
pub struct Shipped {
    pub name: String,
    pub key: String,
    pub bytes: u64,
}

/// One pass of [`Shipper::due`], ended at `at_us`: what shipped, and each store that did not and why.
#[derive(Default)]
pub struct Pass {
    pub at_us: u64,
    pub shipped: Vec<Shipped>,
    pub failed: Vec<(String, Refusal)>,
    /// The stores that had failed and are not there any more, so nothing of them is behind.
    pub gone: Vec<String>,
    /// The stores whose copy in the bucket is not the one a [`Shipper::lone`] one put there.
    pub other: Vec<String>,
    /// Whether a later look has found a copy of each store a [`Shipper::lone`] one put in its place: until then it cannot
    /// say that nobody else writes there.
    pub own: bool,
}

impl Pass {
    /// What shipped, or the first store's failure.
    pub fn all(self) -> R<Vec<Shipped>> {
        match self.failed.into_iter().next() {
            Some((_, why)) => Err(why),
            None => Ok(self.shipped),
        }
    }
}

/// The longest wait between two tries of a store that keeps failing, in seconds.
pub const RETRY_MAX_S: u64 = 60;

/// What a shipper knows of one store.
#[derive(Clone, Copy, Default)]
struct Look {
    /// When it is next looked at (µs).
    next: u64,
    /// The hash of the copy the bucket last took from this shipper: noted once it is written, never before, and
    /// forgotten when a later try fails, for a write that failed here may have reached the bucket.
    shipped: Option<[u8; 32]>,
    /// How many times in a row it has failed.
    failed: u32,
    /// The hash of the sealed copy a [`Shipper::lone`] one put last: no other has it, for each is sealed with a nonce of
    /// its own. Forgotten when a try fails, as `shipped` is, and once another copy was found in its place.
    put: Option<[u8; 32]>,
    /// Whether a later look has found the copy put here in its place.
    seen: bool,
}

/// Where a store's copy lives: `store/<name>` for the machine's, `store/worlds/<world>/<name>` for a world's (a key is
/// never a folder of another, as one store's path can be inside another's).
pub fn object_key(e: &Entry) -> String {
    let mut s = e.path.split('/');
    match (s.next(), s.next()) {
        (Some("worlds"), Some(w)) => format!("{PREFIX}worlds/{w}/{}", e.name),
        _ => format!("{PREFIX}{}", e.name),
    }
}

/// From where in a world's log a support was in force: the store generation the log is in, the epoch of the claim that
/// writes it, and how many records it had then. No clock: a world restored from an earlier record writes on under a later
/// epoch, so the supports of the hours that were lost never pass for the newest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Since {
    pub generation: Option<String>,
    pub epoch: u64,
    pub record: u64,
}

/// Every support a world has had (#9580), beside its newest: `store/worlds/<world>/supports/<epoch>-<record>-<hash>`,
/// under `supports/g/<label>/` for a world whose log is in a store generation of its own (its epochs and records begin
/// again there). Each is written once, never over another, and never taken away.
pub struct Supports(pub String);

/// One of them: where it lies, and what its name says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub key: String,
    pub epoch: u64,
    pub record: u64,
    /// SHA-256 of the copy ([`pack`]).
    pub hash: [u8; 32],
}

impl Supports {
    pub fn of(world: &str, generation: Option<&str>) -> Supports {
        let under = generation.map_or_else(String::new, |g| format!("g/{g}/"));
        Supports(format!("{PREFIX}worlds/{world}/supports/{under}"))
    }

    fn read(&self, key: &str) -> Option<Kept> {
        let mut parts = key.strip_prefix(&self.0)?.split('-');
        let kept = Kept {
            key: key.to_owned(),
            epoch: parts.next()?.parse().ok()?,
            record: parts.next()?.parse().ok()?,
            hash: from_hex(parts.next()?).ok()?.try_into().ok()?,
        };
        parts.next().is_none().then_some(kept)
    }

    /// Those that lie in the bucket, the newest first: by epoch, then by record. No copy is read.
    pub fn list(&self, bucket: &impl Store) -> R<Vec<Kept>> {
        let keys = bucket.list(&self.0)?;
        let mut out: Vec<Kept> = keys.iter().filter_map(|k| self.read(k)).collect();
        out.sort_by(|a, b| (b.epoch, b.record, &b.key).cmp(&(a.epoch, a.record, &a.key)));
        Ok(out)
    }

    /// Keeps the copy `plain`, in force since `since`, unless the newest there is the same one from no later on; what
    /// was written.
    pub fn keep(
        &self,
        bucket: &impl Store,
        key: &Key,
        since: &Since,
        plain: &[u8],
    ) -> R<Option<Shipped>> {
        let hash = sha256(plain);
        let there = |k: &Kept| k.hash == hash && k.epoch <= since.epoch && k.record <= since.record;
        if self.list(bucket)?.first().is_some_and(there) {
            return Ok(None);
        }
        let k = format!(
            "{}{:020}-{:020}-{}",
            self.0,
            since.epoch,
            since.record,
            to_hex(&hash)
        );
        let sealed = key.seal(&k, plain)?;
        match bucket.put(&k, &sealed, When::Absent) {
            Ok(_) => {}
            // The name holds the copy's hash: a try whose answer was lost, or another run at once, has written this one.
            Err(e) if e.name == "precondition-failed" && bucket.get(&k)?.is_some() => {}
            Err(e) => return Err(e),
        }
        Ok(Some(Shipped {
            name: "supports".into(),
            key: k,
            bytes: sealed.len() as u64,
        }))
    }
}

/// Asked when a support is kept ([`Supports::keep`]): from where in the world's log it is in force.
pub type InForce = Box<dyn Fn() -> R<Since> + Send>;

/// Asked before a store is written: whether this program is still the one that may. A refusal holds the write back and is
/// that store's failure, tried again like any other.
pub type May = Box<dyn Fn() -> R<()> + Send>;

/// Asked for a changed copy before it is written, by a store's owner that can tell a damaged file: the files to write in
/// its place, or `None` for the copy as it is. The last argument opens the copy the bucket holds, `None` where it holds
/// none. A refusal is that store's failure, and the bucket keeps what it has.
pub type Mend =
    Box<dyn Fn(&Entry, &Files, &dyn Fn() -> R<Option<Files>>) -> R<Option<Files>> + Send>;

/// Told after each pass how the stores stand.
pub type Told = Box<dyn Fn(&Standing) + Send>;

/// Ships a machine's stores: each when it has changed, at most every `ship_s` seconds. The clock is the caller's.
pub struct Shipper<S: Store> {
    pub bucket: S,
    pub key: Key,
    pub root: PathBuf,
    pub stores: Vec<Entry>,
    pub hooks: BTreeMap<String, Hook>,
    /// None: nobody else writes these keys.
    pub may: Option<May>,
    /// Nobody else should write these keys, and no claim keeps another from it (the directory's, #9853): at each look at
    /// a store, a copy in the bucket that is not the one put here last is told ([`Pass::other`]). It holds nothing back.
    pub lone: bool,
    /// None: no support is kept but the newest (a world with no store has no log to place it in).
    pub since: Option<InForce>,
    /// None: every copy is written as it is.
    pub mend: Option<Mend>,
    /// Taken off the front of each store's path before it is read under `root` (a world's own folder: `worlds/<world>/`,
    /// when `root` is that folder); its key keeps the whole path.
    pub strip: String,
    staging: PathBuf,
    looks: BTreeMap<String, Look>,
}

impl<S: Store> Shipper<S> {
    /// `stores` already resolved for this machine's worlds ([`resolve`]).
    pub fn new(
        bucket: S,
        key: Key,
        root: PathBuf,
        stores: Vec<Entry>,
        staging: PathBuf,
    ) -> Shipper<S> {
        Shipper {
            bucket,
            key,
            root,
            stores,
            hooks: BTreeMap::new(),
            may: None,
            lone: false,
            since: None,
            mend: None,
            strip: String::new(),
            staging,
            looks: BTreeMap::new(),
        }
    }

    /// Ships every store whose time has come and whose copy differs from the last one shipped. `clock` is read before
    /// and after each store, as one may take minutes. A store that fails (its copy, or a call to the bucket) stays
    /// unshipped: it is tried again 1 s after the try ended, then 2, 4 and so on to [`RETRY_MAX_S`], until it goes
    /// through. It holds no other up: the stores that failed come last, and before them the ones that ship most often
    /// (a world's list of erased words first).
    pub fn due(&mut self, clock: &dyn Fn() -> u64) -> Pass {
        let mut pass = Pass::default();
        let mut order: Vec<(bool, u64, usize)> = Vec::new();
        for (i, e) in self.stores.iter().enumerate() {
            let failing = self.looks.get(&object_key(e)).is_some_and(|l| l.failed > 0);
            order.push((failing, e.ship_s, i));
        }
        order.sort_unstable();
        for (_, _, i) in order {
            let e = &self.stores[i];
            let k = object_key(e);
            let mut look = self.looks.get(&k).copied().unwrap_or_default();
            let start = clock();
            if start < look.next {
                continue;
            }
            let mut other = false;
            let tried = self.ship(e, &k, &mut look, &mut other);
            if other {
                pass.other.push(e.name.clone());
            }
            match tried {
                // Not there (yet): looked for again in the next pass.
                Ok(None) => {
                    if look.failed > 0 {
                        pass.gone.push(e.name.clone());
                    }
                    look.failed = 0;
                }
                Ok(Some((hash, shipped))) => {
                    look = Look {
                        next: start.saturating_add(e.ship_s.saturating_mul(1_000_000)),
                        shipped: Some(hash),
                        failed: 0,
                        put: look.put,
                        seen: look.seen,
                    };
                    pass.shipped.extend(shipped);
                }
                Err(why) => {
                    let wait_s = (1u64 << look.failed.min(6)).min(RETRY_MAX_S);
                    look.next = clock().saturating_add(wait_s * 1_000_000);
                    look.shipped = None;
                    look.put = None;
                    look.failed = look.failed.saturating_add(1);
                    pass.failed.push((e.name.clone(), why));
                }
            }
            self.looks.insert(k, look);
        }
        // One that keeps failing has put nothing that could be found.
        let tried = |l: &&Look| l.failed > 0 || l.shipped.is_some();
        let looks = || self.looks.values();
        pass.own = looks().any(|l| l.seen) && looks().filter(tried).all(|l| l.seen);
        pass.at_us = clock();
        pass
    }

    /// Whether `found`, what lies under a store's key, is not the copy this shipper put there last. Each such copy once,
    /// and none while it does not know which is its own (nothing put yet, or a write that may have arrived).
    fn others(&self, look: &mut Look, found: Option<&Object>) -> bool {
        let Some(put) = look.put else {
            return false;
        };
        let own = found.is_some_and(|o| sha256(&o.bytes) == put);
        look.seen |= own;
        look.put = own.then_some(put);
        !own
    }

    /// One store looked at: `None` where its file is not there, else its copy's hash, and what was written when that
    /// is not `look.shipped`, the hash the bucket holds already. `other`: another's copy was found in its place.
    fn ship(
        &self,
        e: &Entry,
        k: &str,
        look: &mut Look,
        other: &mut bool,
    ) -> R<Option<([u8; 32], Option<Shipped>)>> {
        let since = match (e.copy, &self.since) {
            (Copy::Supports, None) => return Ok(None),
            (Copy::Supports, Some(since)) => Some(since),
            _ => None,
        };
        let local = Entry {
            path: e
                .path
                .strip_prefix(&self.strip)
                .unwrap_or(&e.path)
                .to_owned(),
            ..e.clone()
        };
        let Some(files) = copy(&self.root, &local, &self.hooks, &self.staging)? else {
            return Ok(None);
        };
        let plain = pack(&files);
        let hash = sha256(&plain);
        if look.shipped == Some(hash) {
            // A bucket that does not answer now is asked at the next look: nothing waits to be written.
            if self.lone
                && let Ok(found) = self.bucket.get(k)
            {
                *other = self.others(look, found.as_ref());
            }
            return Ok(Some((hash, None)));
        }
        // Nothing is asked of the bucket for a program that may not write.
        let may = || self.may.as_ref().map_or(Ok(()), |may| may());
        may()?;
        if let Some(since) = since {
            let since = since()?;
            let world = e.path.split('/').nth(1).unwrap_or_default();
            let supports = Supports::of(world, since.generation.as_deref());
            let kept = supports.keep(&self.bucket, &self.key, &since, &plain)?;
            return Ok(Some((hash, kept)));
        }
        // The order is what keeps another writer's copy safe, however long the write takes: the old copy's tag, then
        // whether this program may still write, then the write, which holds only on that tag (or where nothing lay).
        // Who may write after us writes after our last asking, so after our reading of the tag: a copy it puts before
        // our write ends has another tag, and ours is refused; one it puts later replaces ours.
        let old = self.bucket.get(k)?;
        *other = self.others(look, old.as_ref());
        let last = || match &old {
            Some(o) => unpack(&self.key.open(k, &o.bytes)?).map(Some),
            None => Ok(None),
        };
        let mended = match &self.mend {
            Some(mend) => mend(e, &files, &last)?,
            None => None,
        };
        let etag = old.map(|o| o.etag);
        let sealed = self
            .key
            .seal(k, &mended.map_or(plain, |files| pack(&files)))?;
        may()?;
        let when = etag.as_deref().map_or(When::Absent, When::Is);
        self.bucket.put(k, &sealed, when)?;
        look.put = self.lone.then(|| sha256(&sealed));
        Ok(Some((
            hash,
            Some(Shipped {
                name: e.name.clone(),
                key: k.to_owned(),
                bytes: sealed.len() as u64,
            }),
        )))
    }
}

/// How often a store that keeps failing is said again, in seconds.
pub const SAID_AGAIN_S: u64 = 600;

/// A failing store as last said: why, since when it has been behind and when that was said (µs).
struct Behind {
    name: &'static str,
    why: String,
    since: u64,
    said: u64,
}

/// What a program says of its passes ([`Shipper::due`]): a store's failure, once and then every [`SAID_AGAIN_S`] with how
/// long it has been behind, that it ships again, and each copy another one put in its place.
#[derive(Default)]
pub struct Said {
    behind: BTreeMap<String, Behind>,
    /// Whether another's copy was found. Kept until the program ends: nothing seen here shows that the other one has
    /// stopped, only that it has not written since.
    other: bool,
    /// Whether every copy put here was found in its place once.
    own: bool,
}

impl Said {
    /// The lines to say after `pass`: `shipping again` only for a store that has shipped.
    pub fn lines(&mut self, pass: &Pass) -> Vec<String> {
        let mut out = Vec::new();
        let now = pass.at_us;
        let behind = |since: u64| now.saturating_sub(since) / 1_000_000;
        for s in &pass.shipped {
            if let Some(b) = self.behind.remove(&s.name) {
                out.push(format!(
                    "backup: shipping again: {} ({} s behind)",
                    s.name,
                    behind(b.since)
                ));
            }
        }
        for name in &pass.gone {
            self.behind.remove(name);
        }
        self.own |= pass.own;
        for name in &pass.other {
            self.other = true;
            out.push(format!(
                "backup: {name}: the copy in the bucket is not the one put here last: another one writes to the same \
                 bucket, or somebody changed or removed the copy"
            ));
        }
        for (name, e) in &pass.failed {
            let why = format!("{}: {}", e.name, e.detail);
            let b = self.behind.get(name);
            if b.is_some_and(|b| b.why == why && behind(b.said) < SAID_AGAIN_S) {
                continue;
            }
            let since = b.map_or(now, |b| b.since);
            out.push(format!(
                "backup: not shipped, tried again until it is (after 1 s, then up to {RETRY_MAX_S} s apart): {name} \
                 ({} s behind): {why}",
                behind(since)
            ));
            let said = now;
            let behind = Behind {
                name: e.name,
                why,
                since,
                said,
            };
            self.behind.insert(name.clone(), behind);
        }
        out
    }

    /// How the stores stand after a pass that ended at `at_us`.
    pub fn standing(&self, at_us: u64) -> Standing {
        let secs = |since: u64| at_us.saturating_sub(since) / 1_000_000;
        let behind = self.behind.values().map(|b| (b.name, secs(b.since)));
        let other = (self.other || self.own).then_some(self.other);
        Standing(behind.collect(), other)
    }
}

/// The stores that are behind: for each its last refusal's name and for how long, in seconds. And whether another one
/// writes to the same bucket ([`Shipper::lone`]): `None` while that is not known. No store's name, key or path, for a
/// program's health figures are read by more than its operator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing(pub Vec<(&'static str, u64)>, pub Option<bool>);

// --- Running in the owning program (O20b, #3523) ------------------------------------------------------------------

/// The setting that names the bucket ([`Bucket::from_env`]).
pub const URL_ENV: &str = "SOULS_BACKUP_URL";
/// A shorter interval for a drill or a test, in seconds: each store ships at most this often (never less often than
/// the list says).
pub const SHIP_S_ENV: &str = "SOULS_BACKUP_SHIP_S";

/// The bucket a program's stores ship to: the offsite bucket, or a folder standing in for it.
pub enum Bucket {
    S3(S3),
    Folder(Folder),
}

impl Store for Bucket {
    fn get(&self, key: &str) -> R<Option<Object>> {
        match self {
            Bucket::S3(s) => s.get(key),
            Bucket::Folder(f) => f.get(key),
        }
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        match self {
            Bucket::S3(s) => s.put(key, bytes, when),
            Bucket::Folder(f) => f.put(key, bytes, when),
        }
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        match self {
            Bucket::S3(s) => s.list(prefix),
            Bucket::Folder(f) => f.list(prefix),
        }
    }

    fn listed(&self, prefix: &str) -> R<Vec<(String, Tag)>> {
        match self {
            Bucket::S3(s) => s.listed(prefix),
            Bucket::Folder(f) => f.listed(prefix),
        }
    }

    fn delete(&self, key: &str) -> R<()> {
        match self {
            Bucket::S3(s) => s.delete(key),
            Bucket::Folder(f) => f.delete(key),
        }
    }

    fn head(&self, key: &str) -> R<Option<(u64, String)>> {
        match self {
            Bucket::S3(s) => s.head(key),
            Bucket::Folder(f) => f.head(key),
        }
    }
}

impl Bucket {
    /// The bucket `SOULS_BACKUP_URL` names, or `None` when it is not set.
    pub fn from_env() -> Option<R<Bucket>> {
        let url = std::env::var(URL_ENV)
            .ok()
            .filter(|u| !u.trim().is_empty())?;
        Some(Bucket::parse(url.trim(), |k| {
            std::env::var(k).unwrap_or_default()
        }))
    }

    /// [`Bucket::parse`] with the keys from the process environment (O3c's store setting, #3529).
    pub fn from_spec(spec: &str) -> R<Bucket> {
        Bucket::parse(spec, |k| std::env::var(k).unwrap_or_default())
    }

    /// `folder:<path>` (or a bare path), or the offsite URL's form `[s3:]http(s)://<host>/<bucket>[/<prefix>]`
    /// ([`S3::from_url`]: the keys from `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`, the region from
    /// `AWS_DEFAULT_REGION`, default `auto`, R2's). A refusal never repeats the URL: its host is a machine's address.
    pub fn parse(spec: &str, var: impl Fn(&str) -> String) -> R<Bucket> {
        let spec = spec.trim();
        if let Some(p) = spec.strip_prefix("folder:") {
            return Ok(Bucket::Folder(Folder::new(PathBuf::from(p))));
        }
        if spec.starts_with("s3:") || spec.contains("://") {
            return S3::from_url(spec, var).map(Bucket::S3);
        }
        Ok(Bucket::Folder(Folder::new(PathBuf::from(spec))))
    }

    /// This bucket as a world's store ([`S3::for_world`]): whole objects past ureq's 10 MiB cap. A folder has no cap.
    pub fn for_world(self) -> Bucket {
        match self {
            Bucket::S3(s) => Bucket::S3(s.for_world()),
            f => f,
        }
    }

    /// What kind of store this is, for a line a person reads; never its address or its keys.
    pub fn what(&self) -> &'static str {
        match self {
            Bucket::S3(_) => "the offsite bucket",
            Bucket::Folder(_) => "a folder standing in for the offsite bucket",
        }
    }
}

/// A world's own stores (#6752): every line of the checked-in list under `worlds/<world>/` but the log and its
/// checkpoints (O3 ships those), whichever program writes it (worldd's words and tokens, the gateway's uploads, the
/// operator's generation label). The world's shipper ships them all, and O12's restore brings them all back.
pub fn world_stores(world: &str) -> R<Vec<Entry>> {
    let prefix = format!("worlds/{world}/");
    Ok(resolve(&checked_in()?, &[world])
        .into_iter()
        .filter(|e| e.path.starts_with(&prefix) && e.copy != Copy::O3)
        .collect())
}

/// The checked-in list's lines that `owner` keeps, `<world>` filled in with `worlds` ([`resolve`]).
pub fn owned_by(owner: &str, worlds: &[&str]) -> R<Vec<Entry>> {
    Ok(resolve(&checked_in()?, worlds)
        .into_iter()
        .filter(|e| e.owner == owner)
        .collect())
}

#[allow(clippy::disallowed_methods)] // Operations: when a store last shipped is wall time; nothing here is on a tick.
pub(crate) fn unix_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as u64)
}

/// What a program adds to its shipper ([`run`]).
#[derive(Default)]
pub struct With {
    pub hooks: BTreeMap<String, Hook>,
    pub may: Option<May>,
    /// [`Shipper::lone`].
    pub lone: bool,
    pub since: Option<InForce>,
    pub mend: Option<Mend>,
    /// Told after each pass how the stores stand.
    pub standing: Option<Told>,
}

/// `stores` with a drill's or a test's shorter interval `most` (`SOULS_BACKUP_SHIP_S`), never longer than the list's.
/// They stand by the list's own intervals, so a pass still looks first at the ones that ship most often
/// ([`Shipper::due`]) where that makes them all the same.
fn shortened(mut stores: Vec<Entry>, most: Option<u64>) -> Vec<Entry> {
    stores.sort_by_key(|e| e.ship_s);
    if let Some(most) = most {
        for e in &mut stores {
            e.ship_s = e.ship_s.min(most.max(1));
        }
    }
    stores
}

/// Starts `program`'s shipper on a thread of its own: once a second it ships each of `shipper.stores` whose time has
/// come and that changed ([`Shipper::due`]), saying a failure once until it ships again ([`Said`]). The bucket is
/// `SOULS_BACKUP_URL`'s ([`Bucket::from_env`]) and the key `SOULS_BACKUP_KEY_FILE`'s. With no bucket set nothing ships;
/// a bucket set with no usable key, or a bucket refused, is refused here (a program refuses to start rather than run
/// thinking its stores are shipped). Returns the one line the program says at start.
pub fn run(
    program: &'static str,
    root: PathBuf,
    stores: Vec<Entry>,
    with: With,
    strip: &str,
) -> R<String> {
    let bucket = match Bucket::from_env() {
        None => {
            return Ok(format!(
                "{program}: backup: no bucket ({URL_ENV} is not set); its stores are not shipped"
            ));
        }
        // A world's stores are whole objects past ureq's 10 MiB cap (a world's uploads: up to 200 MB, #6752): read
        // and written as a world's are (`for_world`), else the shipper's own check of the last copy fails.
        Some(b) => b?.for_world(),
    };
    let Some(key) = Key::from_env() else {
        return refuse(
            "backup-key",
            format!("{URL_ENV} is set but SOULS_BACKUP_KEY_FILE is not"),
        );
    };
    let most = std::env::var(SHIP_S_ENV).ok();
    let stores = shortened(stores, most.and_then(|s| s.parse().ok()));
    let names: Vec<String> = stores.iter().map(|e| e.name.clone()).collect();
    let said = format!(
        "{program}: backup: shipping {} to {}",
        names.join(", "),
        bucket.what()
    );
    let staging = root.join(".backup-staging");
    let mut shipper = Shipper::new(bucket, key?, root, stores, staging);
    shipper.hooks = with.hooks;
    shipper.may = with.may;
    shipper.lone = with.lone;
    shipper.since = with.since;
    shipper.mend = with.mend;
    shipper.strip = strip.to_owned();
    std::thread::Builder::new()
        .name("backup".into())
        .spawn(move || {
            let mut said = Said::default();
            loop {
                let pass = shipper.due(&unix_us);
                for line in said.lines(&pass) {
                    eprintln!("{program}: {line}");
                }
                if let Some(tell) = &with.standing {
                    tell(&said.standing(pass.at_us));
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        })
        .or_else(|e| refuse("backup", e.to_string()))?;
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("souls-backup-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("held")).unwrap();
        std::fs::write(d.join("a"), "a").unwrap();
        std::fs::write(d.join("held/model"), "a model").unwrap();
        d
    }

    /// #9986: a world's words wait until its removal list has been looked at, so the list comes first in a pass, also
    /// in a test or a drill, where every store has the same interval.
    #[test]
    fn a_shorter_interval_keeps_the_removal_list_first() {
        let d = scratch("order");
        let words = d.join("worlds/w/log.text");
        std::fs::create_dir_all(words.join("uploads")).unwrap();
        for file in ["text", "removed"] {
            std::fs::write(words.join(file), "").unwrap();
        }
        let stores = shortened(world_stores("w").unwrap(), Some(1));
        assert!(stores.iter().all(|e| e.ship_s == 1));
        let bucket = Folder::new(d.join("bucket"));
        let key = Key::from_passphrase(b"a recovery passphrase for the test").unwrap();
        let mut shipper = Shipper::new(bucket, key, d.clone(), stores, d.join("staging"));
        let looked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let told = std::sync::Arc::clone(&looked);
        shipper.mend = Some(Box::new(move |e, _, _| {
            told.lock().unwrap().push(e.name.clone());
            Ok(None)
        }));
        let pass = shipper.due(&|| 1);
        assert!(pass.failed.is_empty());
        assert_eq!(*looked.lock().unwrap(), ["removals", "text"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_moved_while_the_others_are_read_is_in_the_copy() {
        let d = scratch("moved");
        let lists = Cell::new(0);
        // Released from `held/` right after the first listing, as the gateway does.
        let files = steady(&d, || {
            let l = listing(&d, "")?;
            lists.set(lists.get() + 1);
            if lists.get() == 1 {
                std::fs::rename(d.join("held/model"), d.join("model")).unwrap();
            }
            Ok(l)
        })
        .unwrap();
        let want = [("a", "a"), ("model", "a model")];
        assert_eq!(files, want.map(|(f, b)| (f.to_owned(), b.into())));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_replaced_by_one_of_the_same_length_and_time_is_seen() {
        let d = scratch("replaced");
        let (a, new) = (d.join("a"), d.with_extension("new"));
        let lists = Cell::new(0);
        let files = steady(&d, || {
            let l = listing(&d, "")?;
            lists.set(lists.get() + 1);
            if lists.get() == 1 {
                let time = std::fs::metadata(&a).unwrap().modified().unwrap();
                std::fs::write(&new, "b").unwrap();
                let f = std::fs::File::options().write(true).open(&new).unwrap();
                f.set_modified(time).unwrap();
                std::fs::rename(&new, &a).unwrap();
            }
            Ok(l)
        })
        .unwrap();
        assert_eq!(lists.get(), 4, "the first copy is not taken");
        assert_eq!(files[0], ("a".to_owned(), b"b".to_vec()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn files_that_change_during_every_copy_are_no_copy() {
        let d = scratch("changing");
        // Cut short, and longer again, after each listing: never the length it had, for its time may be the same.
        let lists = Cell::new(0usize);
        let copy = steady(&d, || {
            let l = listing(&d, "")?;
            lists.set(lists.get() + 1);
            std::fs::write(d.join("a"), "x".repeat((lists.get() + 1) % 2)).unwrap();
            Ok(l)
        });
        assert_eq!(copy.unwrap_err().name, "store-changing");
        assert_eq!(lists.get(), 2 * STEADY_TRIES);
        let _ = std::fs::remove_dir_all(&d);
    }
}
