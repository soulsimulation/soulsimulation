//! #9916: a world whose log ends before a record its newest checkpoint holds: the file was deleted, emptied or copied by
//! hand, a disk image is of two moments, or a disk said it had written and had not. No crash does it, for a checkpoint
//! waits until the log is on the disk.
//!
//! Its start used to go on writing that log. The new records took numbers the checkpoint has passed, so each later start
//! passed over them, or landed inside one and was refused. Now:
//!
//! - The old log is set aside whole (`log.lost-<n>`) and a new one begins at the checkpoint's record
//!   (`sim::log::compact::begin_at`). The world starts from its checkpoint; what it does from then on is there at every
//!   later start.
//! - What is missing is kept in `log.missing`, said in the journal once, and is `log_missing` in `health.json` at every
//!   start: `from`, the first record the old log did not hold; `to`, the checkpoint's. The checkpoint holds what those
//!   did. What was done after it is lost, and how much that was is not known.
//! - The public stream may show what was lost, so it begins anew from the checkpoint (#9486).
//!
//! **A world with a store is not started** ([`BEHIND`]). The store may hold those records and later ones, which a start
//! from the checkpoint would number new ones over: a restore brings them back, and the refusal names its command. Nothing
//! of it is changed. No retry can help, so on a machine with a supervisor the world is held ([`held`]): the unit does
//! not start it again and the watcher tells it with the reason.
//!
//! A log that lost only records after its newest checkpoint looks like one cut off by a power cut, and is not noticed.

use std::path::Path;

use replica::effects::Refusal;
use sim::checkpoint::Root;
use sim::log::compact::{begin_at, read_cut};
use sim::log::{FileStore, HEADER_LEN, Log, Recovered};
use supervisor::EXIT_HELD;
use supervisor::health::{self, Event};

/// The refusal of a world with a store whose log ends before its checkpoint.
pub const BEHIND: &str = "log-behind-checkpoint";
/// What is missing, beside the log: lines `from`, `to`, `at` (the machine's clock, ms) and `aside`.
const FILE: &str = "log.missing";

/// What a world's log lost, as [`FILE`] keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// The first record the old log did not hold; none where it could not be read.
    pub from: Option<u64>,
    /// The first record of the new log.
    pub to: u64,
    pub at_ms: i64,
    /// The old log's name now; none where there was no record in it.
    pub aside: Option<String>,
}

impl Missing {
    pub fn read(dir: &Path) -> Option<Missing> {
        let text = std::fs::read_to_string(dir.join(FILE)).ok()?;
        let of = |name: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
        };
        Some(Missing {
            from: of("from").and_then(|n| n.parse().ok()),
            to: of("to")?.parse().ok()?,
            at_ms: of("at")?.parse().ok()?,
            aside: of("aside").map(str::to_owned),
        })
    }

    fn write(&self, dir: &Path) -> Result<(), Refusal> {
        let mut text = format!("to {}\nat {}\n", self.to, self.at_ms);
        if let Some(from) = self.from {
            text.push_str(&format!("from {from}\n"));
        }
        if let Some(aside) = &self.aside {
            text.push_str(&format!("aside {aside}\n"));
        }
        worldd::view_out::write_whole(&dir.join(FILE), text.as_bytes())
    }

    /// `log_missing` in `health.json`.
    pub fn json(&self) -> String {
        let from = self.from.map_or("null".to_owned(), |n| n.to_string());
        format!(
            "{{\"from\":{from},\"to\":{},\"at_ms\":{}}}",
            self.to, self.at_ms
        )
    }
}

/// The exit code of a start refused so ([`BEHIND`]): where the supervisor keeps the restart record of the world in `dir`
/// (`<root>/health/`, the folder being `<root>/worlds/<world>`), the reason goes there and the world is held; elsewhere 1.
pub fn held(dir: &Path, now_ms: i64) -> i32 {
    let at = || Some((dir.parent()?.parent()?, dir.file_name()?.to_str()?));
    let Some((root, world)) = at().filter(|(r, w)| !health::read(r, w).is_empty()) else {
        return 1;
    };
    // The watcher tells this, in public too: nothing of the world's copies, and no name. The journal has the command.
    let why = format!(
        "held: {BEHIND}: its log ends before its newest checkpoint; what to do is in its journal and in \
         v2/docs/runbook/world-restarting.md"
    );
    if let Err(e) = health::record(root, world, now_ms, Event::Exit(why)) {
        eprintln!("worldd: health record: {e}");
    }
    EXIT_HELD
}

/// Opens the log in `dir` as a start does, read on from its newest checkpoint `root`; a log that ends before that
/// checkpoint is set aside and begun anew first, or refused where the world, `name`, is `stored`. A log that does not
/// is opened as ever: only its length is looked at besides.
pub fn open(
    dir: &Path,
    name: &str,
    root: Option<&Root>,
    stored: bool,
    epoch: u64,
    now_ms: i64,
) -> Result<(FileStore, Recovered), Refusal> {
    let path = dir.join("log");
    let place = root.and_then(|r| r.log);
    let open = || {
        let (log, found) = Log::open_at(FileStore::open(&path)?, epoch, place)?;
        Ok((log.close(), found))
    };
    let was = open();
    let Some(record) = root.map(|r| r.record).filter(|r| *r > 0) else {
        return was;
    };
    let len = std::fs::metadata(&path).map_or(0, |m| m.len());
    let bare = len <= HEADER_LEN as u64;
    let behind = match &was {
        Ok((_, f)) => f.first + (f.records.len() as u64) < record || len < f.end as u64,
        // A compacted log's cut names a record the empty file does not hold.
        Err(e) => bare && e.name == "log-cut-bad",
    };
    if !behind {
        return was;
    }
    // What was found the first time, where that start was stopped before its end: the cut may be the new one already.
    let known = Missing::read(dir).filter(|m| m.to == record);
    let from = match bare {
        _ if known.is_some() => known.and_then(|m| m.from),
        true => Some(read_cut(&path).ok().flatten().map_or(0, |c| c.at.record)),
        false => sim::log::look(&path)
            .ok()
            .map(|f| f.first + f.records.len() as u64),
    };
    let ends = from.map_or("cannot be read".to_owned(), |n| {
        format!("ends at record {n}")
    });
    if stored {
        return Err(Refusal {
            name: BEHIND,
            detail: format!(
                "the log {ends}, and the newest checkpoint holds the records before {record}. The store may hold what \
                 is missing and what came after, so nothing is changed here. Restore the world from it: \
                 ops world-restore {name} --to <a new folder> (v2/docs/runbook/restore.md)"
            ),
        });
    }
    let mut missing = Missing {
        from,
        to: record,
        at_ms: now_ms,
        aside: None,
    };
    // Before the log is changed: from then on nothing else says that it was short.
    missing.write(dir)?;
    let aside = begin_at(&path, record, place, epoch)?;
    missing.aside = aside.and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
    missing.write(dir)?;
    drop(was); // The old log's lock, held until the new one was in its place.
    eprintln!(
        "worldd: the log {ends}, and the newest checkpoint holds the records before {record}: the world starts from \
         that checkpoint, and anything done after it is lost. {} A new log begins at record {record}",
        missing
            .aside
            .as_ref()
            .map_or("The old log held nothing.".to_owned(), |a| format!(
                "The old log is kept as {a}."
            ))
    );
    open()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_missing_is_read_back_as_it_was_written() {
        let dir = std::env::temp_dir().join(format!("lost-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Missing::read(&dir), None);
        for (from, aside) in [(Some(3), Some("log.lost-1".to_owned())), (None, None)] {
            let m = Missing {
                from,
                to: 9,
                at_ms: 17,
                aside,
            };
            m.write(&dir).unwrap();
            assert_eq!(Missing::read(&dir), Some(m));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
