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
//! `archive-remake-unfinished`, or the archive's own refusal (`archive-hash`, `archive-missing`, ...).
//!
//! **Remake** is for a world that is stopped. An archive that is the log's it leaves as it is, and one that is ahead of the
//! log it refuses. Any other one it copies to `aside/archive-<seconds>/`, reads each copy back, and only then takes it away
//! and packs the shipped records into a new one, which it compares. The copy stays: it may hold records nothing else does.
//! From the first removal until the new one is compared the store holds a mark ([`MARK`]); a run that was cut off is
//! finished by the next.
//!
//! The store is `--store`, else `$WORLDD_STORE`, else `$DIRECTORY_STORE_URL`, as `ops world-restore` reads it. The world's
//! store generation has to be said, by its folder (whose `generation` file names it) or by its label: without it the tool
//! would read the archive of an earlier life of the world.

use std::collections::VecDeque;
use std::path::Path;

use archive::{Head, Packer, R, Row, refuse};
use directoryd::directory::store::{Store, When};
use replica::directory::WorldRecord;
use replica::effects::Header;
use replica::encode::to_hex;
use supervisor::bucket::{Bucket, Generation, Under};
use worldd::shipping::{self, Piece};

use crate::world::err;
use crate::world_restore::ReadOnly;

/// Beside the archive while it is made again: the label under `aside/` that holds the one before.
const MARK: &str = "archive.remake";

struct Asked {
    instance: String,
    /// Where the world's history is in the store.
    prefix: String,
    store: Generation<Bucket>,
    record: WorldRecord,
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
    let label = match (arg("--generation"), arg("--dir")) {
        (Some(label), None) => Some(label).filter(|l| l != "none"),
        (None, Some(dir)) => {
            let dir = Path::new(&dir);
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
    println!("generation: {}", label.as_deref().unwrap_or("none"));
    let store = Generation::new(
        Bucket::from_spec(&spec)?.for_world(),
        world,
        label.as_deref(),
    );
    let key = WorldRecord::key(&world.lineage, world.zone);
    let Some(record) = store.get(&key)? else {
        return refuse("record-missing", key);
    };
    Ok(Asked {
        instance: instance.clone(),
        prefix: format!("h/{instance}/{}/", to_hex(&world.lineage)),
        record: WorldRecord::read(&record.bytes)?,
        store,
    })
}

pub fn compare(args: &[String]) -> R<()> {
    let a = asked(args, "archive-compare")?;
    let store = ReadOnly(&a.store);
    let piece = |at| Ok(shipping::piece_at(&store, &a.record, at)?.map(|p| p.1));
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
    let piece = |at| Ok(shipping::piece_at(&a.store, &a.record, at)?.map(|p| p.1));
    let label = format!("archive-{}", worldd::answers::now() / 1_000_000);
    let done = remade(&a.store, &a.prefix, &label, piece)?;
    println!("archive-remake: {}: {done}", a.instance);
    Ok(())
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
    let rows = archive::closed_rows(history, head, Header::read(&log.header)?.epoch)?;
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

/// The world's archive under `prefix` made again from the shipped records if it is not theirs, the one before copied to
/// `aside/<label>/` (see the module). What was done.
fn remade<S: Store>(
    store: &S,
    prefix: &str,
    label: &str,
    mut piece: impl FnMut(u64) -> R<Option<Piece>>,
) -> R<String> {
    let history = Under {
        store,
        prefix: prefix.to_owned(),
    };
    let mark = history.get(MARK)?;
    let label = match &mark {
        Some(m) => String::from_utf8(m.bytes.clone())
            .map_err(|_| err("archive-bad", "the remake's mark names no label"))?,
        None => label.to_owned(),
    };
    let aside = Under {
        store,
        prefix: format!("aside/{label}/{prefix}"),
    };
    if mark.is_none() {
        let Some(live) = history.get("archive/head")? else {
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
        // Every piece is read once before anything is taken away.
        let mut log = Shipped::new(&mut piece, true)?;
        while log.next()?.is_some() {}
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
        }
        if history
            .get("archive/head")?
            .is_none_or(|h| h.etag != live.etag)
        {
            return refuse(
                "archive-changed",
                "the archive's head changed while it was copied; is the world stopped? Nothing was taken away",
            );
        }
        history.put(MARK, label.as_bytes(), When::Absent)?;
    }
    // From here on every object under `archive/` has its copy, or was made of the shipped records by a run cut off.
    let head = head_of(&aside)?.ok_or_else(|| err("archive-missing", "the copied head"))?;
    let base = archive::stored_base(&aside, "", &head)?;
    history.delete("archive/head")?;
    for key in history.list("archive/")? {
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
    history.delete(MARK)?;
    Ok(format!(
        "made again from the shipped log: {}; the one before is under aside/{label}/",
        counted(reach, &new)
    ))
}

#[cfg(test)]
mod tests;
