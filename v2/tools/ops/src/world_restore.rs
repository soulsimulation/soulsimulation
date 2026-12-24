//! `ops world-restore <instance> --to <folder>` (#6590): a placed world's folder, the one `worldd serve` runs, rebuilt
//! from the bucket alone. Runbook: `v2/docs/runbook/restore.md` ("The one command"); the operator's wrapper is
//! `v2/tools/ops/world-restore.sh`.
//!
//! ```text
//! ops world-restore <instance> --to <new folder> [--from <support folder>] [--store <store>] [--generation <label>]
//! ```
//!
//! 1. **Fetch,** as O12's restore does ([`shipping::fetch`]): the directory record, the checkpoint pointer, one
//!    checkpoint and the pieces after it, each piece's CRC checked and a gap refused. The store is `--store`, else
//!    `$WORLDD_STORE`, else `$DIRECTORY_STORE_URL` (as `worldd serve` reads it), under the world's store generation
//!    (`--generation`, else the support folder's `generation` file, else the label the world's own stores last
//!    shipped, #6752, read first from where step 4 reads them). Every call is a read: the store is wrapped so a
//!    write is refused (`restore-read-only`), and a read-only key is enough.
//! 2. **Check** the checkpoint as a served world's start reads it ([`worldd::answers::restore`]): its CRC, every record
//!    against the hash that names it, its seed; its world and record must be the pointer's, and it must name its place
//!    in the log (K4b), at or before its record: the log's durable place when it was sealed, which may trail the
//!    record it holds (#7041). One that does not is refused, never passed over.
//! 3. **Write the folder** in the shape the compactor leaves (`sim::log` rules 8 and 9): `checkpoints/ckpt-<record>`,
//!    and `log` with the log's header, a hole up to the place it is kept from, then the records from there to the
//!    last one shipped, each encoded by the log's own record encoder, so they sit at the offsets the lost log had;
//!    `log.cut` names that place and its note, the archive's part number there (`worldd`'s compactor, rule 5). The log
//!    is read back by the log's own reader before the tool says it is done. Where it is kept from is where the
//!    compactor would have kept it: a fork's from the checkpoint's place (its archive numbers by record and fills what
//!    it lacks from the pieces); any other world's from the part its archive's closed objects reach in the store (read
//!    as its archiver opens it), or the checkpoint if that is earlier, so the archive resumes with no gap; an archive
//!    that reaches past the pieces' last part, or a fork's past their last record, is refused
//!    (`restore-archive-ahead`), never numbered over. That reads
//!    the pieces from record 0, the one read beyond O12's: the place of every record is worked out as the writer made
//!    it, and the checkpoint's must come out exactly. A world with no checkpoint shipped gets its whole log from
//!    record 0, written by the log's own writer, with no cut.
//! 4. **`header`** from the pieces (every piece names the same T6 header bytes, or the restore is refused), and the
//!    world's own stores (its words, `tokens`, `tokens.souls`, the gateway's `uploads/`, `generation`) by O20's restore
//!    ([`backup::restore_world`]) from `$SOULS_BACKUP_URL`'s bucket when it is set, else the world's store, with the
//!    key `$SOULS_BACKUP_KEY_FILE` names.
//! 5. **The support files** the release's bundle gives (a seed of the same facts for an imported world, `worldd fork`
//!    of the template at the world's pinned build for a created one), copied from `--from` when it is given:
//!    [`SUPPORT`]. Its `world.json` must name this instance. The world's own `facts.json` and `world.json` are among
//!    its stores (#7797), shipped when it is placed or reseeded: step 4 brings them back, and the support folder's are
//!    used only when the bucket holds none, so an imported world needs nothing from the lost machine.
//!    The rest of a world's support is one of its stores too (#9580: `boot`, `entries/` and the others as one copy,
//!    `support`, shipped at the world's start and when a file of it has changed). When the bucket holds it, the
//!    support is the world's own and nothing is copied from `--from`; a fork's is first checked as its start checks
//!    it ([`worldd::boot::fork_fits`]), and one that does not fit is not used at all. Beside the newest the bucket
//!    keeps every one the world has had, each from the record of the log on from which it was in force: the one taken is
//!    the newest that is not past the end of the log restored, that opens and that fits ([`backup::supports_for`]). A
//!    line names it, and one each that was passed over and why. A world whose support never
//!    shipped gets `--from`'s as before, and a fork's is then checked the same way: a template a release changed
//!    since the world was made is refused (`restore-support-mismatch`), as is a fork with no `facts.json` of its own
//!    in the bucket (`restore-no-facts`), never restored to a folder its start refuses. `--from-only` leaves the
//!    bucket's support where it is and takes `--from`'s: the operator's own choice of support. For a world that is not
//!    a fork a given `--from` is always taken so, as before.
//!    Such a world's own support comes back with no `--from`; the folder that run writes is the `--from` of the restore
//!    (its start checks no `boot`, and the bucket keeps one copy: `restore.md`, "An imported world").
//!
//! It claims nothing. **Who claims is decided by how the folder is started:** `worldd serve` with no store and no
//! `$SOULS_BACKUP_URL` runs a drill copy that claims and ships nothing (with that one set it ships its stores, claim or
//! not: `restore.md`); with the store it takes the next epoch as any restart does
//! ([`shipping::take_over`]), and the store then refuses the old writer (`claim-taken`). The folder must not exist or
//! be empty: a restore never writes over a world. A mark ([`backup::UNFINISHED`]) lies in it from before the first file
//! until the last is on the disk, so one that was cut off is not taken for a restored world: not by this command as
//! `--from`, not by `worldd serve`, not by the backup's shipper. A restore takes away only the mark it wrote itself: one
//! whose folder was moved aside while it ran is refused at its end (`restore-folder-moved`) and leaves the folder that
//! lies there now as it is.
//!
//! Prints the fetch's lines, then `world-restore: <instance> records <first> to <end>, checkpoint <record|none>,
//! <n> stores, header <hash>, build <the build the directory pins>`.

use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use archive::{R, refuse};
use directoryd::directory::store::{Object, Store, When};
use replica::encode::to_hex;
use sim::log::{At, FileStore, Log};
use supervisor::bucket::{Bucket, Generation, Under};
use worldd::shipping::{self, Piece};

use crate::world::err;

/// The epoch of a served world's log (`worldd serve` opens every log at it).
const EPOCH: u64 = 1;

/// What the release's bundle gives a placed world's folder (a seed's or a fork's), copied from `--from`. Everything else
/// in a folder is the bucket's, rebuilt by the world at its start, or allowed to be lost (`restore.md`).
pub const SUPPORT: [&str; 16] = [
    "world.json",
    "facts.json",
    "facts.courses",
    "header.kinds",
    // A fork's kept kinds text (#7715): the pinned revisions a later build makes otherwise are served from it.
    "world.kinds",
    "boot",
    "bodies.json",
    "births.json",
    "entry.json",
    "moves.json",
    "stock.json",
    "library",
    "entries",
    backup::ENTRIES_HELD,
    backup::ENTRIES_MADE,
    backup::ENTRIES_SHOWN,
];

/// Folders of support beside [`SUPPORT`]'s, copied whole.
const SUPPORT_DIRS: [&str; 1] = ["hatches"];

/// The store, read only: a restore writes nothing to the bucket (`ops stores-restore` too).
pub(crate) struct ReadOnly<S>(pub(crate) S);

impl<S: Store> Store for ReadOnly<S> {
    fn get(&self, key: &str) -> R<Option<Object>> {
        self.0.get(key)
    }

    fn put(&self, key: &str, _: &[u8], _: When) -> R<String> {
        refuse("restore-read-only", format!("a write to {key}"))
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.0.list(prefix)
    }

    fn delete(&self, key: &str) -> R<()> {
        refuse("restore-read-only", format!("a delete of {key}"))
    }
}

fn io<T>(path: &Path, r: std::io::Result<T>) -> R<T> {
    r.or_else(|e| refuse("io", format!("{}: {e}", path.display())))
}

fn say(line: &str) {
    println!("{line}");
}

const USAGE: &str = "ops world-restore <instance> --to <new folder> [--from <support folder> [--from-only]] \
                     [--store <store>] [--generation <label>]";

/// `ops world-restore ...`. A refusal after the folder is begun takes away what it wrote (the folder was empty or
/// absent), so the restore can be run again.
pub fn run(args: &[String]) -> R<()> {
    let to = args
        .iter()
        .position(|a| a == "--to")
        .and_then(|k| args.get(k + 1))
        .map(PathBuf::from);
    let existed = to.as_ref().is_some_and(|t| t.exists());
    // Only a folder this run has begun, which was absent or empty, is ever cleaned: a world's is never touched.
    let mut began = None;
    let out = restore(args, &mut began);
    if out.is_err()
        && let (Some(to), Some(mark)) = (&to, &began)
    {
        clear(to, existed, mark);
    }
    out
}

/// Whether the mark in `to` is the one this restore wrote. Its folder may have been moved aside while it ran, and
/// another restore begun in one of the same name: that one's mark and files are never this one's to take away.
fn ours(to: &Path, mark: &std::fs::File) -> bool {
    let there = std::fs::symlink_metadata(to.join(backup::UNFINISHED));
    match (there, mark.metadata()) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

/// Takes away what a refused restore wrote: only while its own mark is there, so never from a folder it had finished,
/// nor from another's. The mark goes last, once nothing else is left: this may be cut off too.
fn clear(to: &Path, existed: bool, mark: &std::fs::File) {
    if !ours(to, mark) {
        return;
    }
    let mark = to.join(backup::UNFINISHED);
    let rest = || {
        std::fs::read_dir(to)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
    };
    for p in rest().filter(|p| *p != mark) {
        let _ = std::fs::remove_dir_all(&p).or_else(|_| std::fs::remove_file(&p));
    }
    if rest().all(|p| p == mark) {
        let _ = std::fs::remove_file(&mark);
    }
    if !existed {
        let _ = std::fs::remove_dir(to);
    }
}

/// Makes the folder with the mark that it is not finished ([`backup::UNFINISHED`]), on the disk before anything else is.
/// The mark's lock is held while the file returned is open, which says that this restore still runs.
fn begin(to: &Path) -> R<std::fs::File> {
    io(to, std::fs::create_dir_all(to))?;
    let mark = to.join(backup::UNFINISHED);
    let text = "A restore into this folder has begun and not ended. If none is running, it was cut off: restore again \
                into a new, empty folder. Keep this one: if a world has run in it since, it may hold hours that are \
                nowhere else.\n";
    let written = std::fs::File::create_new(&mark).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        Ok(f)
    });
    let mark = io(&mark, written)?;
    // A file system without locks only cannot say that the restore runs.
    let _ = mark.try_lock();
    io(to, std::fs::File::open(to).and_then(|d| d.sync_all()))?;
    Ok(mark)
}

/// Takes the restore's own mark away, once every file and folder is on the disk.
fn finish(to: &Path, mark: &std::fs::File) -> R<()> {
    fn synced(at: &Path) -> std::io::Result<()> {
        if std::fs::symlink_metadata(at)?.is_dir() {
            for e in std::fs::read_dir(at)? {
                synced(&e?.path())?;
            }
        }
        std::fs::File::open(at)?.sync_all()
    }
    io(to, synced(to))?;
    if !ours(to, mark) {
        return refuse(
            "restore-folder-moved",
            format!(
                "{}: the folder this restore began was moved or replaced while it ran, so it is not finished: restore \
                 again into a new, empty folder",
                to.display()
            ),
        );
    }
    let mark = to.join(backup::UNFINISHED);
    io(&mark, std::fs::remove_file(&mark))?;
    io(to, std::fs::File::open(to).and_then(|d| d.sync_all()))
}

fn restore(args: &[String], began: &mut Option<std::fs::File>) -> R<()> {
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .cloned()
    };
    let (Some(instance), Some(to)) = (args.first(), arg("--to")) else {
        return refuse("usage", USAGE);
    };
    let world = supervisor::World::parse(instance).map_err(|e| err("usage", &e))?;
    let to = PathBuf::from(to);
    let from = arg("--from").map(PathBuf::from);
    let from_only = args.iter().any(|a| a == "--from-only");
    if from_only && from.is_none() {
        return refuse("usage", format!("{USAGE}: --from-only needs --from"));
    }
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let Some(spec) = arg("--store")
        .or_else(|| env("WORLDD_STORE"))
        .or_else(|| env("DIRECTORY_STORE_URL"))
    else {
        return refuse(
            "usage",
            format!("{USAGE}: no store (--store, $WORLDD_STORE or $DIRECTORY_STORE_URL)"),
        );
    };
    // Neither from a folder whose restore was cut off, nor into one.
    for d in from.iter().chain([&to]) {
        backup::finished(d)?;
    }
    let generation = match (arg("--generation"), &from) {
        (Some(g), _) => Some(g),
        (None, Some(f)) => supervisor::generation(f).map_err(|e| err("generation-bad", &e))?,
        (None, None) => None,
    };
    if std::fs::read_dir(&to).is_ok_and(|mut d| d.next().is_some()) {
        return refuse(
            "restore-folder-not-empty",
            format!("{}: a restore never writes over a world", to.display()),
        );
    }
    let mark = &*began.insert(begin(&to)?);
    // #6752: else the label the world's stores last shipped. Its copy is keyed outside every generation, so it is read
    // before the world's objects, from the backup's bucket or the world's store as the other stores are (step 4).
    let generation = match generation {
        Some(g) => Some(g),
        None => {
            io(&to, std::fs::create_dir_all(&to))?;
            let lineage = to_hex(&world.lineage);
            let got = match Bucket::from_env().transpose()?.map(Bucket::for_world) {
                Some(b) => backup::restore_world_store(&ReadOnly(b), &lineage, &to, "generation")?,
                None => backup::restore_world_store(
                    &ReadOnly(Bucket::from_spec(&spec)?.for_world()),
                    &lineage,
                    &to,
                    "generation",
                )?,
            };
            let label = got
                .map(|_| supervisor::generation(&to).map_err(|e| err("generation-bad", &e)))
                .transpose()?
                .flatten();
            if let Some(g) = &label {
                say(&format!(
                    "generation: {g}, as the world's stores last shipped it"
                ));
            }
            label
        }
    };
    // #7797: the world's own `world.json` and `facts.json` are among its stores; the support folder's are used only
    // when the bucket holds none. Whether it is a fork is read from the support's `world.json`, else the world's own.
    let fork = match &from {
        Some(f) if f.join("world.json").is_file() => support_world(f, instance)?,
        _ => {
            io(&to, std::fs::create_dir_all(&to))?;
            let lineage = to_hex(&world.lineage);
            let got = match Bucket::from_env().transpose()?.map(Bucket::for_world) {
                Some(b) => backup::restore_world_store(&ReadOnly(b), &lineage, &to, "world-json")?,
                None => backup::restore_world_store(
                    &ReadOnly(Bucket::from_spec(&spec)?.for_world()),
                    &lineage,
                    &to,
                    "world-json",
                )?,
            };
            got.is_some() && support_world(&to, instance)?
        }
    };
    // A world that is not a fork (an imported one) is restored as before: a support that is given is the one used.
    // Its start checks no `boot`, so nothing here could tell a copy from the bucket from the one the operator means.
    let from_only = from_only || (from.is_some() && !fork);
    let store = ReadOnly(Generation::new(
        Bucket::from_spec(&spec)?.for_world(),
        world,
        generation.as_deref(),
    ));
    // Before the pieces: a world that still runs ships and archives meanwhile, and its archive is not to look ahead of
    // the pieces for that.
    let archived = Archived::read(&store, instance, &world)?;
    let f = shipping::fetch(&store, &world.lineage, world.zone)?;
    for line in &f.log {
        say(line);
    }
    let header = header_of(&f.pieces)?;
    let end = f
        .pieces
        .last()
        .map_or(0, |p| p.first + p.records.len() as u64);
    io(&to, std::fs::create_dir_all(&to))?;
    let reach = archived.next(fork, &header)?;
    // Any other world's is held against its parts as its log is rebuilt ([`kept_log`]).
    if fork {
        fork_not_ahead(reach, end)?;
    }
    let first = rebuild_log(
        &to,
        &world,
        f.checkpoint.as_ref().map(|(r, b)| (*r, b.as_slice())),
        fork,
        &f.pieces,
        |at| Ok(shipping::piece_at(&store, &f.record, at)?.map(|p| p.1)),
        reach,
    )?;
    io(&to, std::fs::write(to.join("header"), &header))?;
    // O20: the world's own stores, keyed by its lineage, from the backup's bucket (read only too).
    let lineage = to_hex(&world.lineage);
    // Its support is chosen among those the bucket keeps, once its facts are there to check it by.
    let backups = Bucket::from_env()
        .transpose()?
        .map(|b| ReadOnly(b.for_world()));
    let mut restored = match &backups {
        Some(b) => backup::restore_world_but(b, &lineage, &to, &["support"])?,
        None => backup::restore_world_but(&store, &lineage, &to, &["support"])?,
    };
    // The label the log was fetched under, written after the world's stores: a shipped label never overrides it.
    if let Some(g) = &generation {
        io(
            &to,
            std::fs::write(to.join(supervisor::GENERATION_FILE), format!("{g}\n")),
        )?;
    }
    // `--from-only`: the bucket's copies of the world's support stay there, and `--from`'s is the one used.
    let label = generation.as_deref();
    let (support, unfit) = match &backups {
        _ if from_only => (None, false),
        Some(b) => own_support(b, &lineage, label, end, fork, &to)?,
        None => own_support(&store, &lineage, label, end, fork, &to)?,
    };
    let own = support.is_some();
    restored.extend(support);
    for r in &restored {
        say(&format!(
            "store {}: {} files, {} bytes",
            r.name, r.files, r.bytes
        ));
    }
    if unfit && from.is_none() {
        return refuse(
            "restore-support-mismatch",
            "no copy of the world's support in the bucket fits its facts and header, and no --from is given",
        );
    }
    let has = |name: &str| restored.iter().any(|r| r.name == name && r.files > 0);
    let pinned = to_hex(&f.record.build);
    if own {
        // Its own ([`own_support`] named it); nothing is taken from `--from`.
    } else if let Some(f) = &from {
        // Nothing of the world's own says which facts it was made from: a fork's facts would then be the support's,
        // which fit themselves. Only a support the operator forces is taken so.
        if fork && !from_only && !has("facts") {
            return refuse(
                "restore-no-facts",
                "the bucket holds no facts.json of the world's own, so nothing says whether this support is the one it \
                 was made with: give its support by hand (--from <folder> --from-only)",
            );
        }
        copy_support(f, &to)?;
        // What the world's start checks first, before this says it is restored: a template a release has changed
        // since the world was made gives a `boot` that names other facts or kinds.
        if fork && let Err(why) = worldd::boot::fork_fits(&to) {
            return refuse(
                "restore-support-mismatch",
                format!(
                    "the support in {} is not the one this world was made with ({why}), and the bucket holds no \
                     support of the world's own that fits: nothing is restored; the directory pins build {}",
                    f.display(),
                    pinned
                ),
            );
        }
    } else {
        say(
            "support: none copied (no --from): the folder has the world's own world.json and facts.json when its stores \
             shipped them; the rest is a seed of those facts on its build (or a fork of its template)",
        );
    }
    let hash = replica::effects::Header::read(&header)?.hash().to_bytes();
    finish(&to, mark)?;
    say(&format!(
        "world-restore: {instance} records {first} to {end}, checkpoint {}, {} stores, header {}, build {}",
        f.checkpoint
            .as_ref()
            .map_or_else(|| "none".to_owned(), |(r, _)| r.to_string()),
        restored.len(),
        to_hex(&hash),
        to_hex(&f.record.build)
    ));
    Ok(())
}

/// The world's own support from the bucket (#9580), laid into `to`: the first that opens and fits of those
/// [`backup::supports_for`] names for a log up to record `end`, each one copy that was read together. A fork's is
/// checked as its start checks it. One that does not fit is taken away whole, never mixed with another. Says which it
/// took, and of each it passed over why. Second: whether there were any and none was taken.
fn own_support(
    bucket: &impl Store,
    lineage: &str,
    generation: Option<&str>,
    end: u64,
    fork: bool,
    to: &Path,
) -> R<(Option<backup::Restored>, bool)> {
    let key = backup::Key::from_env().transpose()?;
    let all = backup::supports_for(bucket, key.as_ref(), lineage, generation, end)?;
    let Some(key) = key else {
        return Ok((None, false));
    };
    let not_used = |why: &str, what: &str| {
        say(&format!(
            "support: the bucket's copy of the world's own {why}: not used: {what}"
        ))
    };
    for (i, f) in all.iter().enumerate() {
        let files = match backup::found(bucket, &key, f) {
            Err(e) if e.name == "store-unreachable" => return Err(e),
            Err(e) => {
                not_used(
                    &format!("does not open ({}: {})", e.name, e.detail),
                    &f.what,
                );
                continue;
            }
            Ok(files) => files,
        };
        let bytes = backup::lay_support(&files, to)?;
        if fork && let Err(why) = worldd::boot::fork_fits(to) {
            for name in backup::SUPPORT {
                let p = to.join(name);
                let _ = std::fs::remove_dir_all(&p).or_else(|_| std::fs::remove_file(&p));
            }
            let why = format!("does not fit its facts and header ({why})");
            not_used(&why, &f.what);
            continue;
        }
        let past = format!("is in force only past the end of the log restored ({end} records)");
        for late in all[i + 1..].iter().filter(|l| l.late && !f.late) {
            not_used(&past, &late.what);
        }
        let late = match f.late {
            true => ", from past the end of the log restored: no earlier one fits",
            false => "",
        };
        say(&format!(
            "support: the world's own, from its stores: {}{late}; none taken from --from",
            f.what
        ));
        return Ok((
            Some(backup::Restored {
                name: "support".into(),
                path: to.to_path_buf(),
                files: files.len(),
                bytes,
            }),
            false,
        ));
    }
    Ok((None, !all.is_empty()))
}

/// The folder's `checkpoints/` and `log` from the shipped checkpoint (`record` and its bytes) and the pieces through
/// their end (`pieces` as fetched, `piece(at)` a piece starting at `at` read from the store); the record the log starts at.
/// The log is kept from the checkpoint's place, which is at or before its record (`sim::checkpoint` rule 7: the log's
/// durable place when it was sealed), or from earlier as [`kept_log`] says: for a world that is not a fork, from the
/// part `archived`, which its archive's closed objects reach, if that is earlier (#6761). A world with no checkpoint is
/// kept from record 0.
fn rebuild_log(
    to: &Path,
    world: &supervisor::World,
    checkpoint: Option<(u64, &[u8])>,
    fork: bool,
    pieces: &[Piece],
    piece: impl FnMut(u64) -> R<Option<Piece>>,
    archived: u64,
) -> R<u64> {
    let end = pieces
        .last()
        .map_or(0, |p| p.first + p.records.len() as u64);
    Ok(match checkpoint {
        // A fork's archive numbers by record and fills what it lacks from the pieces: the log from the checkpoint's
        // place.
        Some((record, bytes)) if fork => {
            let place = checked_checkpoint(to, world, record, bytes)?;
            write_cut_log(
                &to.join("log"),
                place,
                0,
                &records_from(pieces, place.record, end)?,
            )?;
            place.record
        }
        // Any other world's archive resumes at its last closed object's end and numbers parts from the cut's note: the
        // log is kept from that part's record (or the checkpoint's place, if earlier), as the compactor keeps it. At
        // its start the world brings its public history to that part from the archive's closed objects (#6761).
        // Every record's place is worked out as the writer made it, and the checkpoint's must come out exactly.
        Some((record, bytes)) => {
            let place = checked_checkpoint(to, world, record, bytes)?;
            let (cut, note, records) = kept_log(piece, place, end, archived)?;
            say(&format!(
                "log: kept from record {} (part {note}; the archive's closed objects reach part {archived})",
                cut.record
            ));
            write_cut_log(&to.join("log"), cut, note, &records)?;
            cut.record
        }
        None => {
            let records = records_from(pieces, 0, end)?;
            if !fork {
                let parts = records.iter().filter(|r| !sim::recorder::is_input(r));
                parts_not_ahead(archived, parts.count() as u64, end)?;
            }
            write_whole_log(&to.join("log"), &records)?;
            0
        }
    })
}

/// Whether the support folder's `world.json` is a fork's, once it is checked to name `instance`.
pub(crate) fn support_world(from: &Path, instance: &str) -> R<bool> {
    let path = from.join("world.json");
    let text = io(&path, std::fs::read_to_string(&path))?;
    let meta =
        replica::rules::json::parse(&text).map_err(|e| err("restore-support-invalid", &e))?;
    if meta.get("name").and_then(|v| v.str()) != Some(instance) {
        return refuse(
            "restore-support-mismatch",
            format!("{}: not the world {instance}", path.display()),
        );
    }
    Ok(meta.get("fork") == Some(&replica::rules::json::Value::Bool(true)))
}

/// The T6 header bytes every piece names: one, or the restore is refused.
fn header_of(pieces: &[Piece]) -> R<Vec<u8>> {
    let Some(first) = pieces.first() else {
        return refuse(
            "restore-nothing-shipped",
            "the bucket holds no piece of this world's log",
        );
    };
    if pieces.iter().any(|p| p.header != first.header) {
        return refuse("restore-header-differs", "the pieces name two headers");
    }
    Ok(first.header.clone())
}

/// The records `from..end` the pieces hold, in order.
fn records_from(pieces: &[Piece], from: u64, end: u64) -> R<Vec<Vec<u8>>> {
    let start = pieces.first().map_or(end, |p| p.first);
    if from < start || from > end {
        return refuse(
            "restore-gap",
            format!("the pieces hold records {start} to {end}; the log needs them from {from}"),
        );
    }
    Ok(pieces
        .iter()
        .flat_map(|p| (p.first..).zip(&p.records))
        .filter(|(n, _)| *n >= from)
        .map(|(_, b)| b.clone())
        .collect())
}

/// Writes the shipped checkpoint to `<to>/checkpoints/` and reads it as a served world's start does: it must verify,
/// be this world's, hold `record` records and name its place in the log, at or before `record` (the log's durable
/// place when it was sealed, often a few records behind: #7041). That place is where the log is opened from.
fn checked_checkpoint(to: &Path, world: &supervisor::World, record: u64, bytes: &[u8]) -> R<At> {
    let dir = to.join("checkpoints");
    io(&dir, std::fs::create_dir_all(&dir))?;
    let path = dir.join(format!("ckpt-{record:020}"));
    io(&path, std::fs::write(&path, bytes))?;
    let Some(r) = worldd::answers::restore(&dir)? else {
        return refuse("checkpoint-missing", "the shipped checkpoint did not read");
    };
    if !r.rejected.is_empty() || r.root.record != record {
        return refuse(
            "restore-checkpoint-bad",
            format!("the shipped checkpoint at record {record} does not verify"),
        );
    }
    if r.root.version.lineage.0 != world.lineage || r.root.version.zone != world.zone {
        return refuse(
            "restore-checkpoint-world",
            "the checkpoint is another world's",
        );
    }
    if r.tree.node(r.tree.root()).is_none() {
        return refuse("restore-checkpoint-bad", "the checkpoint has no root");
    }
    match r.root.log {
        Some(at) if at.record <= record => Ok(at),
        Some(at) => refuse(
            "restore-checkpoint-no-place",
            format!(
                "the checkpoint at record {record} names the log's place at record {}, after it",
                at.record
            ),
        ),
        None => refuse(
            "restore-checkpoint-no-place",
            format!("the checkpoint at record {record} names no place in the log"),
        ),
    }
}

/// How far a world's archive in the store reaches, by its head and the newest manifest, as its archiver resumes from
/// them. No object is read.
struct Archived {
    based: bool,
    /// The newest manifest's, the oldest first; none with nothing closed.
    rows: Vec<archive::Row>,
}

impl Archived {
    fn read<S: Store>(store: &S, instance: &str, world: &supervisor::World) -> R<Archived> {
        let prefix = format!("h/{instance}/{}/", to_hex(&world.lineage));
        let history = Under { store, prefix };
        let mut out = Archived {
            based: false,
            rows: Vec::new(),
        };
        let Some(head) = history.get("archive/head")? else {
            return Ok(out);
        };
        let head = archive::Head::read(&head.bytes)?;
        out.based = head.base.is_some();
        if !head.newest.is_empty() {
            let Some(manifest) = history.get(&head.newest)? else {
                return refuse("archive-missing", head.newest);
            };
            out.rows = archive::Manifest::read(&manifest.bytes)?.rows;
            if out.rows.is_empty() {
                return refuse("archive-gap", "the newest manifest names no range");
            }
        }
        Ok(out)
    }

    /// The number after its last closed record: a fork's record; any other world's part, of the epoch its log's
    /// `header` names. 0 with none.
    fn next(&self, fork: bool, header: &[u8]) -> R<u64> {
        let last = if fork {
            self.rows.last()
        } else if self.based {
            return refuse(
                "archive-based-head",
                "a fork's archive, and the world is none",
            );
        } else {
            let epoch = replica::effects::Header::read(header)?.epoch;
            self.rows.iter().rev().find(|r| r.epoch == epoch)
        };
        let Some(last) = last else {
            return Ok(0);
        };
        let end = last.first.checked_add(last.count);
        end.ok_or_else(|| err("archive-gap", "range overflow"))
    }
}

/// A fork's archive whose next record, `next`, is past the end of the shipped pieces is refused, as any other world's is
/// in [`kept_log`].
fn fork_not_ahead(next: u64, end: u64) -> R<()> {
    if next > end {
        return refuse(
            "restore-archive-ahead",
            format!(
                "the archive's next record is {next}, but the shipped pieces end at record {end}: the restored world \
                 would number new records the archive already holds"
            ),
        );
    }
    Ok(())
}

/// The log a restart keeps, from record 0 through `end` as `piece(at)` gives the pieces (each starting at `at`): its
/// first place, the archive's part number there, and the records from there. Kept from the first record whose part
/// number is `archived` (the parts before it are in the archive's closed objects), or from the last part's record at or
/// before the checkpoint's `place` if that is earlier. Each record's place is worked out as the log's writer made it
/// (offset and chain checksum), and the checkpoint's must be met exactly. An archive whose next part is past the
/// pieces' last is refused (`restore-archive-ahead`): the restored world would number new parts the archive holds.
fn kept_log(
    mut piece: impl FnMut(u64) -> R<Option<Piece>>,
    place: At,
    end: u64,
    archived: u64,
) -> R<(At, u64, Vec<Vec<u8>>)> {
    if place.record > end {
        return refuse(
            "restore-gap",
            format!(
                "the pieces end at {end}, before the checkpoint at {}",
                place.record
            ),
        );
    }
    let salt = sim::log::Header::new(EPOCH).salt;
    // The place of the next record, and the parts before it.
    let mut here = At {
        record: 0,
        offset: sim::log::HEADER_LEN as u64,
        crc: salt,
    };
    let mut parts = 0;
    // Where the log may start so far and its part number; the records since; whether that is decided.
    let (mut from, mut kept, mut decided) = ((here, 0), Vec::new(), false);
    let (mut queue, mut scratch) = (std::collections::VecDeque::new(), Vec::new());
    loop {
        if here.record == place.record && here != place {
            return refuse(
                "restore-place-differs",
                format!(
                    "record {}: the pieces do not lead to the checkpoint's place",
                    place.record
                ),
            );
        }
        if !decided {
            if parts != from.1 {
                (from, kept) = ((here, parts), Vec::new());
            }
            decided = parts == archived || here.record == place.record;
        }
        if here.record >= end {
            break;
        }
        if queue.is_empty() {
            let Some(p) = piece(here.record)? else {
                return refuse("restore-gap", format!("no piece at record {}", here.record));
            };
            queue.extend(p.records);
        }
        let Some(b) = queue.pop_front() else {
            return refuse(
                "restore-gap",
                format!("an empty piece at record {}", here.record),
            );
        };
        scratch.clear();
        let crc = sim::log::encode_record(&mut scratch, salt, here.crc, &b)?;
        if !sim::recorder::is_input(&b) {
            parts += 1;
        }
        kept.push(b);
        here = At {
            record: here.record + 1,
            offset: here.offset + scratch.len() as u64,
            crc,
        };
    }
    parts_not_ahead(archived, parts, end)?;
    Ok((from.0, from.1, kept))
}

/// An archive whose next part, `archived`, is past the `parts` the shipped pieces hold is refused.
fn parts_not_ahead(archived: u64, parts: u64, end: u64) -> R<()> {
    if archived > parts {
        return refuse(
            "restore-archive-ahead",
            format!(
                "the archive's next part is {archived}, but the shipped pieces end at part {parts} (record {end}): \
                 the restored world would number new parts the archive already holds"
            ),
        );
    }
    Ok(())
}

/// The log as the compactor leaves it: the header, a hole to `place`, the records from there chained from its
/// checksum, and `log.cut` naming `place` with `note`. Read back from `place` by the log's own reader.
fn write_cut_log(path: &Path, place: At, note: u64, records: &[Vec<u8>]) -> R<()> {
    if place.record == 0 {
        return write_whole_log(path, records);
    }
    let header = sim::log::Header::new(EPOCH);
    let mut bytes = Vec::new();
    let mut prev = place.crc;
    for r in records {
        prev = sim::log::encode_record(&mut bytes, header.salt, prev, r)?;
    }
    let file = io(path, std::fs::File::create_new(path))?;
    io(
        path,
        (|| {
            let mut f = &file;
            f.write_all(&header.to_bytes())?;
            // The hole: no blocks on the disk, the same offsets after it.
            file.set_len(place.offset)?;
            f.seek(SeekFrom::Start(place.offset))?;
            f.write_all(&bytes)?;
            file.sync_all()
        })(),
    )?;
    let cut = sim::log::compact::cut_path(path);
    io(
        &cut,
        (|| {
            let mut f = std::fs::File::create_new(&cut)?;
            f.write_all(&cut_bytes(place, note))?;
            f.sync_all()
        })(),
    )?;
    if sim::log::compact::read_cut(path)?.map(|c| (c.at, c.note)) != Some((place, note)) {
        return refuse("restore-cut-bad", "the cut written does not read back");
    }
    read_back(path, Some(place), records)
}

/// A world with no checkpoint shipped: its whole log from record 0, by the log's own writer.
fn write_whole_log(path: &Path, records: &[Vec<u8>]) -> R<()> {
    let (mut log, found) = Log::open(FileStore::open(path)?, EPOCH)?;
    if !found.records.is_empty() {
        return refuse("restore-log-not-empty", "the log has records already");
    }
    for r in records {
        log.append(r.clone())?;
    }
    log.wait_durable(records.len() as u64)?;
    drop(log.close());
    read_back(path, None, records)
}

/// The log read by its own reader from `place` (or record 0): exactly `records`.
fn read_back(path: &Path, place: Option<At>, records: &[Vec<u8>]) -> R<()> {
    let (log, found) = Log::open_at(FileStore::open(path)?, EPOCH, place)?;
    drop(log.close());
    let first = place.map_or(0, |p| p.record);
    if found.first != first || found.records != records {
        return refuse(
            "restore-log-bad",
            format!(
                "the log written reads back {} records from {}, not {} from {first}",
                found.records.len(),
                found.first,
                records.len()
            ),
        );
    }
    Ok(())
}

/// `log.cut`'s bytes (`sim::log::compact`, rule 2): record, offset, chain checksum, note and their CRC-32C,
/// little-endian. [`sim::log::compact::read_cut`] reads them back before the log is.
fn cut_bytes(at: At, note: u64) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[0..8].copy_from_slice(&at.record.to_le_bytes());
    b[8..16].copy_from_slice(&at.offset.to_le_bytes());
    b[16..20].copy_from_slice(&at.crc.to_le_bytes());
    b[20..28].copy_from_slice(&note.to_le_bytes());
    let c = sim::log::crc32c(0, &b[..28]);
    b[28..32].copy_from_slice(&c.to_le_bytes());
    b
}

/// [`SUPPORT`] and [`SUPPORT_DIRS`] from `from`, those it has, but a file the world's own stores brought back from the
/// bucket (its `facts.json` and `world.json`, #7797): the world's own copy is kept.
fn copy_support(from: &Path, to: &Path) -> R<()> {
    let mut copied = Vec::new();
    for name in SUPPORT.iter().chain(&SUPPORT_DIRS) {
        let (src, dst) = (from.join(name), to.join(name));
        let Ok(meta) = std::fs::symlink_metadata(&src) else {
            continue;
        };
        if meta.is_file() && dst.is_file() {
            continue;
        }
        if meta.is_dir() {
            copy_dir(&src, &dst)?;
        } else if meta.is_file() {
            io(&dst, std::fs::copy(&src, &dst))?;
        } else {
            return refuse(
                "restore-support-invalid",
                format!("{}: not a file or a folder", src.display()),
            );
        }
        copied.push(*name);
    }
    say(&format!("support: {}", copied.join(", ")));
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> R<()> {
    io(to, std::fs::create_dir_all(to))?;
    for e in io(from, std::fs::read_dir(from))? {
        let e = io(from, e)?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let kind = io(&src, e.file_type())?;
        if kind.is_dir() {
            copy_dir(&src, &dst)?;
        } else if kind.is_file() {
            io(&dst, std::fs::copy(&src, &dst))?;
        } else {
            return refuse(
                "restore-support-invalid",
                format!("{}: not a file or a folder", src.display()),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own: tests run at once in one process.
    fn scratch(tag: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!(
            "ops-world-restore-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        d
    }

    #[test]
    fn a_refused_restore_takes_away_its_own_files_and_nothing_from_a_folder_it_had_finished() {
        let d = scratch("clear");
        let files = |d: &Path| std::fs::read_dir(d).map_or(0, |d| d.count());
        let mark = begin(&d).expect("begun");
        assert_eq!(
            backup::finished(&d).unwrap_err().name,
            backup::UNFINISHED,
            "marked before anything else"
        );
        assert!(begin(&d).is_err(), "a second restore does not begin in it");
        std::fs::write(d.join("facts.json"), "{}").unwrap();
        clear(&d, true, &mark);
        assert_eq!(files(&d), 0, "what it wrote, and the mark last");
        // Finished, and the last sync refused after that: whole, so nothing is taken away.
        let mark = begin(&d).expect("begun again");
        std::fs::write(d.join("facts.json"), "{}").unwrap();
        finish(&d, &mark).expect("finished");
        backup::finished(&d).expect("no mark");
        clear(&d, true, &mark);
        assert_eq!(files(&d), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_restore_whose_folder_was_moved_aside_leaves_the_next_ones_alone() {
        let d = scratch("moved");
        let (to, aside) = (d.join("w"), d.join("w.cut-off"));
        let first = begin(&to).expect("begun");
        std::fs::rename(&to, &aside).unwrap();
        // Nothing at its place, and then another restore's folder.
        assert_eq!(finish(&to, &first).unwrap_err().name, "io");
        clear(&to, false, &first);
        let second = begin(&to).expect("the next one begins");
        std::fs::write(to.join("facts.json"), "{}").unwrap();
        assert_eq!(
            finish(&to, &first).unwrap_err().name,
            "restore-folder-moved"
        );
        clear(&to, false, &first);
        assert!(to.join("facts.json").exists(), "its files stay");
        assert!(backup::finished(&to).is_err(), "and its mark");
        assert!(
            backup::finished(&aside).is_err(),
            "the one moved aside is marked too"
        );
        finish(&to, &second).expect("the next one ends as ever");
        backup::finished(&to).expect("whole");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// An input record (`sim::recorder::is_input`): not an archive part.
    fn input(k: u8) -> Vec<u8> {
        let mark = sim::recorder::MARK.as_bytes();
        let mut b = vec![0xa2, 0x00, 0x60 | mark.len() as u8];
        b.extend_from_slice(mark);
        b.push(k);
        b
    }

    /// Records 0 to 9, 3 and 7 inputs, each piece three records long; and each record's place as the log's writer
    /// leaves it.
    type World = (
        Vec<Vec<u8>>,
        Vec<At>,
        Box<dyn FnMut(u64) -> R<Option<Piece>>>,
    );

    fn world() -> World {
        let records: Vec<Vec<u8>> = (0..10u8)
            .map(|k| {
                if k == 3 || k == 7 {
                    input(k)
                } else {
                    vec![k; 5 + k as usize]
                }
            })
            .collect();
        let d = scratch("places");
        let (mut log, _) = Log::open(FileStore::open(&d.join("log")).unwrap(), EPOCH).unwrap();
        let mut places = Vec::new();
        for r in &records {
            places.push(log.durable_at());
            log.append(r.clone()).unwrap();
            log.wait_durable(places.len() as u64).unwrap();
        }
        places.push(log.durable_at());
        drop(log.close());
        let _ = std::fs::remove_dir_all(&d);
        let all = records.clone();
        let piece = move |at: u64| {
            Ok((at < 10).then(|| Piece {
                header: vec![1],
                first: at,
                records: all[at as usize..(at as usize + 3).min(10)].to_vec(),
            }))
        };
        (records, places, Box::new(piece))
    }

    /// The log is kept from the archive's last part (inputs are not parts), or from the checkpoint when that is earlier,
    /// and a checkpoint the pieces do not lead to is refused.
    #[test]
    fn the_log_is_kept_from_the_archives_reach() {
        let (records, places, _) = world();
        let kept = |archived: u64, place: At| {
            let (_, _, piece) = world();
            kept_log(piece, place, 10, archived)
        };
        // Parts 0, 1, 2 are records 0, 1, 2; record 3 is an input, so part 3 is record 4: kept from record 3.
        let (cut, note, rest) = kept(3, places[6]).unwrap();
        assert_eq!((cut, note), (places[3], 3));
        assert_eq!(rest, records[3..].to_vec());
        // The archive reaches past the checkpoint (record 8), to the pieces' end (8 parts): kept from the record after
        // the last part before it, 7 (an input; part 6 is record 8).
        let (cut, note, rest) = kept(8, places[8]).unwrap();
        assert_eq!((cut, note, rest.len()), (places[7], 6, 3));
        let (cut, note, _) = kept(8, places[7]).unwrap();
        assert_eq!((cut, note), (places[7], 6));
        // #7641: an archive past the pieces' last part is refused, naming both, never numbered over.
        let ahead = kept(9, places[8]).expect_err("refused");
        assert_eq!(ahead.name, "restore-archive-ahead");
        assert!(
            ahead.detail.contains("next part is 9")
                && ahead.detail.contains("end at part 8 (record 10)"),
            "{}",
            ahead.detail
        );
        // Nothing archived: the whole log.
        let (cut, note, rest) = kept(0, places[5]).unwrap();
        assert_eq!((cut, note, rest), (places[0], 0, records.clone()));
        let wrong = At {
            crc: places[6].crc ^ 1,
            ..places[6]
        };
        assert_eq!(
            kept(3, wrong).err().map(|e| e.name),
            Some("restore-place-differs")
        );
        assert_eq!(
            kept(
                3,
                At {
                    record: 11,
                    ..places[6]
                }
            )
            .err()
            .map(|e| e.name),
            Some("restore-gap")
        );
    }

    /// The log written from a place holds the lost log's bytes at the same offsets, its cut reads back, and the log's
    /// own reader reads it from there.
    #[test]
    fn a_cut_log_has_the_lost_logs_bytes() {
        let (records, places, _) = world();
        let d = scratch("cut");
        let (mut log, _) = Log::open(FileStore::open(&d.join("lost")).unwrap(), EPOCH).unwrap();
        for r in &records {
            log.append(r.clone()).unwrap();
        }
        log.wait_durable(10).unwrap();
        drop(log.close());
        write_cut_log(&d.join("log"), places[4], 3, &records[4..]).expect("written and read back");
        let (lost, kept) = (
            std::fs::read(d.join("lost")).unwrap(),
            std::fs::read(d.join("log")).unwrap(),
        );
        assert_eq!(lost.len(), kept.len());
        let at = places[4].offset as usize;
        assert_eq!(kept[at..], lost[at..]);
        assert_eq!(kept[..sim::log::HEADER_LEN], lost[..sim::log::HEADER_LEN]);
        assert!(
            kept[sim::log::HEADER_LEN..at].iter().all(|b| *b == 0),
            "a hole before the cut"
        );
        let cut = sim::log::compact::read_cut(&d.join("log"))
            .unwrap()
            .expect("a cut");
        assert_eq!((cut.at, cut.note), (places[4], 3));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A checkpoint of an empty world at `record`, naming the log's place `place` as a served world's does when it
    /// is sealed (`sim::checkpoint` rule 7).
    fn checkpoint(world: &supervisor::World, record: u64, place: At) -> Vec<u8> {
        use replica::ids::{Minter, Scope, Version};
        let d = scratch("ckpt");
        let mut c = sim::checkpoint::Checkpoints::open(&d, 1, Default::default()).unwrap();
        let kind = replica::encode::Name::new("souls:place@1").unwrap();
        let mut tree = replica::tree::Tree::start(world.zone, kind);
        let version = Version {
            lineage: Scope(world.lineage),
            zone: world.zone,
            epoch: EPOCH,
            sequence: tree.next(),
        };
        let minter = Minter::at(Scope(world.lineage), 1);
        c.take_at(&mut tree, version, record, Some((place, &minter)), b"")
            .unwrap();
        c.wait().unwrap();
        drop(c);
        let bytes = std::fs::read(d.join(format!("ckpt-{record:020}"))).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        bytes
    }

    /// #7041: a checkpoint names the log's durable place when it was sealed, which trails its record while the log is
    /// behind. Cut at any record, with its place at any record up to it, a fork's folder and any other world's get a
    /// log that a served world's start opens from that place, holding every record from there; a place after its
    /// record is refused.
    #[test]
    fn a_checkpoint_cut_at_any_record_restores() {
        let (records, places, _) = world();
        let world_ = supervisor::World::parse(&format!("{0}-{0}-0", "11".repeat(16))).unwrap();
        let pieces: Vec<Piece> = (0..10)
            .step_by(3)
            .map(|at| Piece {
                header: vec![1],
                first: at,
                records: records[at as usize..(at as usize + 3).min(10)].to_vec(),
            })
            .collect();
        for record in 1..=10u64 {
            for fork in [false, true] {
                for p in 0..=record as usize {
                    let bytes = checkpoint(&world_, record, places[p]);
                    let to = scratch("any");
                    let (_, _, piece) = world();
                    let first = rebuild_log(
                        &to,
                        &world_,
                        Some((record, &bytes)),
                        fork,
                        &pieces,
                        piece,
                        0,
                    )
                    .unwrap_or_else(|e| panic!("record {record}, place {p}, fork {fork}: {e}"));
                    assert!(first <= p as u64, "kept from {first}, after the place {p}");
                    let (log, found) = Log::open_at(
                        FileStore::open(&to.join("log")).unwrap(),
                        EPOCH,
                        Some(places[p]),
                    )
                    .unwrap();
                    drop(log.close());
                    assert_eq!(
                        (found.first, found.records),
                        (p as u64, records[p..].to_vec()),
                        "record {record}, place {p}, fork {fork}: opened from the checkpoint's place"
                    );
                    let _ = std::fs::remove_dir_all(&to);
                }
                if record < 10 {
                    let bytes = checkpoint(&world_, record, places[record as usize + 1]);
                    let to = scratch("after");
                    let (_, _, piece) = world();
                    let refused = rebuild_log(
                        &to,
                        &world_,
                        Some((record, &bytes)),
                        fork,
                        &pieces,
                        piece,
                        0,
                    );
                    assert_eq!(
                        refused.err().map(|e| e.name),
                        Some("restore-checkpoint-no-place")
                    );
                    let _ = std::fs::remove_dir_all(&to);
                }
            }
        }
    }

    /// With no checkpoint shipped the log is kept whole, and an archive past its last part is refused all the same.
    #[test]
    fn a_whole_log_is_refused_when_the_archive_is_ahead_of_it() {
        let (records, _, _) = world();
        let world_ = supervisor::World::parse(&format!("{0}-{0}-0", "11".repeat(16))).unwrap();
        let pieces = [Piece {
            header: vec![1],
            first: 0,
            records,
        }];
        let rebuilt = |archived: u64| {
            let (to, (_, _, piece)) = (scratch("whole"), world());
            let first = rebuild_log(&to, &world_, None, false, &pieces, piece, archived);
            let _ = std::fs::remove_dir_all(&to);
            first.map_err(|e| e.name)
        };
        // Ten records, two of them inputs.
        assert_eq!(rebuilt(8), Ok(0));
        assert_eq!(rebuilt(9), Err("restore-archive-ahead"));
    }

    /// How far an archive reaches is read from its head and its newest manifest; one that names a manifest the store does
    /// not have is refused, and a fork's for a world that is none.
    #[test]
    fn a_forks_archive_reaches_its_last_objects_end() {
        use archive::{Head, Manifest, Row};
        use supervisor::folder::Folder;
        let d = scratch("reach");
        let store = Folder::new(d.join("bucket"));
        let instance = format!("{0}-{0}-0", "11".repeat(16));
        let world = supervisor::World::parse(&instance).unwrap();
        let header = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let read = || Archived::read(&store, &instance, &world).map_err(|e| e.name);
        let reach = || read()?.next(true, &header).map_err(|e| e.name);
        let at = |key: &str| format!("h/{instance}/{}/{key}", "11".repeat(16));
        let head = |newest: &str| {
            let head = Head {
                root: world.zone,
                kind: replica::encode::Name::new("souls:place@1").unwrap(),
                newest: newest.into(),
                base: Some([7; 32]),
            };
            let _ = store.delete(&at("archive/head"));
            let bytes = head.to_bytes().unwrap();
            store
                .put(&at("archive/head"), &bytes, When::Absent)
                .unwrap();
        };
        assert_eq!(reach(), Ok(0), "no archive");
        head("");
        assert_eq!(reach(), Ok(0), "its base alone");
        head("archive/range/b");
        assert_eq!(reach(), Err("archive-missing"));
        let range = Manifest {
            day: 3,
            rows: vec![Row {
                key: "archive/obj/b".into(),
                epoch: 1,
                first: 40,
                count: 7,
                sha256: [0; 32],
            }],
            previous: Some("archive/range/a".into()),
        };
        let bytes = range.to_bytes().unwrap();
        store
            .put(&at("archive/range/b"), &bytes, When::Absent)
            .unwrap();
        assert_eq!(reach(), Ok(47));
        let other = read().unwrap().next(false, &header).unwrap_err();
        assert_eq!(other.name, "archive-based-head");
        fork_not_ahead(47, 47).expect("the pieces hold all of it");
        let ahead = fork_not_ahead(47, 46).expect_err("refused");
        assert_eq!(ahead.name, "restore-archive-ahead");
        assert!(
            ahead.detail.contains("next record is 47") && ahead.detail.contains("end at record 46"),
            "{}",
            ahead.detail
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The records a log needs from a record on, and a gap refused.
    #[test]
    fn records_from_the_pieces() {
        let piece = |first: u64, n: u8| Piece {
            header: vec![1],
            first,
            records: (0..n).map(|k| vec![first as u8 + k]).collect(),
        };
        let pieces = [piece(3, 2), piece(5, 3)];
        assert_eq!(
            records_from(&pieces, 4, 8).expect("held"),
            vec![vec![4], vec![5], vec![6], vec![7]]
        );
        assert_eq!(
            records_from(&pieces, 2, 8).err().map(|e| e.name),
            Some("restore-gap")
        );
        let other = Piece {
            header: vec![2],
            ..piece(1, 1)
        };
        assert_eq!(
            header_of(&[piece(0, 1), other]).err().map(|e| e.name),
            Some("restore-header-differs")
        );
    }
}
