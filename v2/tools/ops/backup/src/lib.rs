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
//!   the machine (`BACKUP_RECOVERY_PASSWORD`). The bucket keeps the newest copy of each store.
//! - **Restoring** writes each copy back to its path and then opens the text store, which finishes every erasure its
//!   removal list names (K16 rule 6): words erased before the loss stay erased whatever copy of the words came back.

//!
//! The list, the seal, the copy and the shipper are `directoryd::backup`, re-exported here: they moved there in O20b
//! (#3523) so directoryd and `worldd serve` run the shipper themselves. The restore is this crate's.

use std::path::{Path, PathBuf};

pub use directoryd::backup::*;
use directoryd::directory::store::{R, Store, refuse};
use replica::encode::to_hex;
use replica::ids::sha256;

// --- Restoring ----------------------------------------------------------------------------------------------------

/// One store restored.
#[derive(Clone, Debug)]
pub struct Restored {
    pub name: String,
    pub path: PathBuf,
    pub files: usize,
    pub bytes: u64,
}

/// Restores `stores` (resolved) from the bucket alone: each store's newest copy written to its path under `root`, with
/// `strip` taken off the front of the path first (a world's own folder: `worlds/<world>/`). A store with no copy is
/// skipped. Then each restored text store is opened, which finishes every erasure its removal list names. `key` is
/// needed only when a copy is found.
pub fn restore<S: Store>(
    bucket: &S,
    key: Option<&Key>,
    stores: &[Entry],
    root: &Path,
    strip: &str,
) -> R<Vec<Restored>> {
    let mut out = Vec::new();
    for e in stores
        .iter()
        .filter(|e| !matches!(e.copy, Copy::O3 | Copy::Supports))
    {
        let k = object_key(e);
        let Some(obj) = bucket.get(&k)? else {
            continue;
        };
        let Some(key) = key else {
            return refuse("backup-key", format!("{k} is sealed and no key is given"));
        };
        let files = unpack(&key.open(&k, &obj.bytes)?)?;
        let rel = e.path.strip_prefix(strip).unwrap_or(&e.path);
        let at = root.join(rel.trim_end_matches('/'));
        // A world's support is written beside its `boot`, which is its path (each file is named from the folder).
        let at = match (e.copy, at.parent()) {
            (Copy::Support, Some(dir)) => dir.to_path_buf(),
            _ => at,
        };
        let mut bytes = 0;
        for (p, b) in &files {
            let to = if p.is_empty() { at.clone() } else { at.join(p) };
            if let Some(dir) = to.parent() {
                io(dir, std::fs::create_dir_all(dir))?;
            }
            if e.copy == Copy::Append && read_if(&to)?.is_some_and(|have| have.len() >= b.len()) {
                continue;
            }
            if e.kind == "sqlite" {
                for s in ["-wal", "-shm", "-journal"] {
                    let mut side = to.clone().into_os_string();
                    side.push(s);
                    let _ = std::fs::remove_file(PathBuf::from(side));
                }
            }
            let tmp = to.with_extension("restoring");
            io(&tmp, std::fs::write(&tmp, b))?;
            io(&to, std::fs::rename(&tmp, &to))?;
            bytes += b.len() as u64;
        }
        out.push(Restored {
            name: e.name.clone(),
            path: at,
            files: files.len(),
            bytes,
        });
    }
    // The removal list again: opening the text store finishes each erasure it names (K16 rule 6).
    for r in &out {
        if stores
            .iter()
            .any(|e| e.name == r.name && e.copy == Copy::TextStore)
        {
            let minter = replica::ids::Minter::new(replica::ids::Scope([0; 16]));
            sim::text::Store::open_dir(&r.path, minter)?.close();
        }
    }
    Ok(out)
}

/// The world's own stores restored into its data folder `dir` (one step of O12's restore): the list's
/// `worlds/<world>/` lines ([`world_stores`]), `<world>` being `world`. The key comes from `SOULS_BACKUP_KEY_FILE`.
pub fn restore_world<S: Store>(bucket: &S, world: &str, dir: &Path) -> R<Vec<Restored>> {
    restore_world_but(bucket, world, dir, &[])
}

/// [`restore_world`] but the stores named in `but` (by their lines' names), which are left in the bucket.
pub fn restore_world_but<S: Store>(
    bucket: &S,
    world: &str,
    dir: &Path,
    but: &[&str],
) -> R<Vec<Restored>> {
    let key = Key::from_env().transpose()?;
    let stores: Vec<Entry> = world_stores(world)?
        .into_iter()
        .filter(|e| !but.contains(&e.name.as_str()))
        .collect();
    restore(
        bucket,
        key.as_ref(),
        &stores,
        dir,
        &format!("worlds/{world}/"),
    )
}

/// One of the world's own stores (by its line's name) restored into `dir`, if the bucket holds a copy (#6752: the
/// store generation label, read before the world's objects, which are under it).
pub fn restore_world_store<S: Store>(
    bucket: &S,
    world: &str,
    dir: &Path,
    name: &str,
) -> R<Option<Restored>> {
    let key = Key::from_env().transpose()?;
    let stores: Vec<Entry> = world_stores(world)?
        .into_iter()
        .filter(|e| e.name == name)
        .collect();
    Ok(restore(
        bucket,
        key.as_ref(),
        &stores,
        dir,
        &format!("worlds/{world}/"),
    )?
    .pop())
}

/// A copy of a world's own support in the bucket (#9580), as a restore tries it.
pub struct Found {
    /// Which one, for a person.
    pub what: String,
    pub key: String,
    /// It is in force only from a record past the end of the log that is restored.
    pub late: bool,
}

/// The copies of `world`'s own support in the order a restore of its log up to record `end` tries them: the newest that
/// was in force by then, then the ones before it, and last the ones from after it, the nearest first. The copy under
/// `support` is the newest kept one again, and stands beside it. Where it is another, something that keeps none wrote it
/// after them all (an older program, a release for a world that sleeps, an operator who put one back): it goes first,
/// unless it is known to be from after the end. A world that was lost between the two writes leaves the same picture, so
/// the copy's name then says which kept one it goes before.
pub fn supports_for<S: Store>(
    bucket: &S,
    key: Option<&Key>,
    world: &str,
    generation: Option<&str>,
    end: u64,
) -> R<Vec<Found>> {
    // A key that may read and not list still gives the newest.
    let (kept, unlisted) = match Supports::of(world, generation).list(bucket) {
        Err(e) if e.name != "store-unreachable" => {
            let why = format!(" (the others cannot be listed: {}: {})", e.name, e.detail);
            (Vec::new(), why)
        }
        listed => (listed?, String::new()),
    };
    let newest = world_stores(world)?
        .into_iter()
        .find(|e| e.copy == Copy::Support)
        .map(|e| object_key(&e))
        .unwrap_or_default();
    let there = bucket.get(&newest)?;
    let Some(key) = key else {
        return match there.is_none() && kept.is_empty() {
            true => Ok(Vec::new()),
            false => refuse(
                "backup-key",
                format!("{newest} is sealed and no key is given"),
            ),
        };
    };
    let hash = there
        .as_ref()
        .and_then(|o| key.open(&newest, &o.bytes).ok())
        .map(|plain| sha256(&plain));
    let newest = |late| Found {
        what: format!("its newest copy{unlisted}"),
        key: newest.clone(),
        late,
    };
    let (mut out, mut after) = (Vec::new(), Vec::new());
    let mut placed = there.is_none();
    for (i, k) in kept.into_iter().enumerate() {
        let late = k.record > end;
        let twin = !placed && hash == Some(k.hash) && (i == 0 || late);
        placed |= twin;
        let one = Found {
            what: format!(
                "the one in force from record {} of claim {}, {}",
                k.record,
                k.epoch,
                &to_hex(&k.hash)[..12]
            ),
            key: k.key,
            late,
        };
        match late {
            // Turned round below.
            true => after.extend(twin.then(|| newest(true)).into_iter().chain([one])),
            false => out.extend([one].into_iter().chain(twin.then(|| newest(false)))),
        }
    }
    if !placed {
        let mut first = newest(false);
        // The one that would be taken without it; `after` still has the nearest last.
        if let Some(k) = out.first().or(after.last()) {
            first.what = format!("{}, not the same as {}", first.what, k.what);
        }
        out.insert(0, first);
    }
    after.reverse();
    out.append(&mut after);
    Ok(out)
}

/// The files of a copy [`supports_for`] found.
pub fn found<S: Store>(bucket: &S, key: &Key, f: &Found) -> R<Files> {
    match bucket.get(&f.key)? {
        Some(o) => unpack(&key.open(&f.key, &o.bytes)?),
        None => refuse("backup-sealed", format!("{}: gone", f.key)),
    }
}

/// The files of a world's support written beside its `boot` in `dir`; how many bytes.
pub fn lay_support(files: &Files, dir: &Path) -> R<u64> {
    let mut bytes = 0;
    for (name, b) in files {
        let to = dir.join(name);
        if let Some(d) = to.parent() {
            io(d, std::fs::create_dir_all(d))?;
        }
        io(&to, std::fs::write(&to, b))?;
        bytes += b.len() as u64;
    }
    Ok(bytes)
}
