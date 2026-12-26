//! Where the log's bytes live, behind one small interface: append, sync, read, and cut back (recovery's only write).
//! [`FileStore`] is a file on the machine's disk; [`Mem`] is a disk in memory that the fault simulation drives (O5),
//! and the text store (K16) reuses: it drops what was not synced at a power cut, cuts writes and fails syncs.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use replica::effects::Refusal;

use super::compact::{Prepared, compact_path, finish, read_cut, sync_dir};
use super::record::At;

type R<T> = Result<T, Refusal>;

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// The storage a log is written to. One writer at a time; a failed sync is final (`v2/crates/sim/src/log/mod.rs`,
/// rule 6), and the log never calls `sync` again on storage whose sync failed.
pub trait Storage: Send {
    /// Writes `bytes` after the last byte.
    fn append(&mut self, bytes: &[u8]) -> R<()>;
    /// Puts every byte appended so far on the disk itself; once it returns Ok they survive a power cut.
    fn sync(&mut self) -> R<()>;
    /// Every byte, synced or not, as the operating system would read them back.
    fn read(&mut self) -> R<Vec<u8>>;
    /// At most `max` bytes from byte `at` on (none past the end): a restart reads the header and the log after its
    /// checkpoint, not the bytes between (K4b). Storage that can seek reads only those.
    fn read_from(&mut self, at: u64, max: usize) -> R<Vec<u8>> {
        let all = self.read()?;
        let from = usize::try_from(at).unwrap_or(usize::MAX).min(all.len());
        Ok(all[from..from.saturating_add(max).min(all.len())].to_vec())
    }
    /// Cuts the storage back to `len` bytes (recovery cutting a torn tail, then syncing).
    fn truncate(&mut self, len: u64) -> R<()>;
    /// Where a compacted log starts (rule 9): none for storage that was never compacted.
    fn cut(&mut self) -> R<Option<At>> {
        Ok(None)
    }
    /// Finishes a compacted copy (rule 9) with every byte appended so far, and appends to it from then on. The flag
    /// says the failure is final, as a failed sync is.
    fn compact(&mut self, p: Prepared) -> Result<(), (Refusal, bool)> {
        drop(p);
        Err((
            Refusal {
                name: "compact-unsupported",
                detail: "this storage is not compacted".into(),
            },
            false,
        ))
    }
}

/// The disk behind [`Mem`]: its bytes, how many of them are durable, and the faults set on it.
#[derive(Clone, Debug, Default)]
pub struct MemDisk {
    pub bytes: Vec<u8>,
    /// Bytes `..durable` survive a power cut.
    pub durable: usize,
    /// Syncs asked for, failed ones included.
    pub syncs: u64,
    /// The sync with this number (from 1) fails: its bytes are never made durable, and, as Linux does, every later
    /// sync reports success without making them durable (the trap a retry falls into).
    pub fail_sync: Option<u64>,
    /// Appends stop after this many more bytes: the append that crosses it writes the bytes before and fails.
    pub write_budget: Option<usize>,
    /// The sync with this number (from 1) never returns until the power is cut: a power cut lands while bytes are
    /// written and not yet synced.
    pub stall_sync: Option<u64>,
    /// Set by a failed sync: the first byte that may never reach the disk.
    pub lost_from: Option<usize>,
    /// Set by a power cut: everything fails until the disk is read back as a new [`Mem`].
    pub off: bool,
}

impl MemDisk {
    /// A power cut: bytes after the last sync are dropped, except the first `keep` of them, which reached the disk
    /// (a write torn at a random byte). Returns the bytes that survive.
    pub fn power_cut(&mut self, keep: usize) -> Vec<u8> {
        // After a failed sync nothing past the durable bytes reaches the disk.
        let unsynced = self.bytes.len() - self.durable;
        let survive = if self.lost_from.is_some() {
            self.durable
        } else {
            self.durable + keep.min(unsynced)
        };
        self.bytes.truncate(survive);
        self.durable = self.bytes.len();
        self.off = true;
        self.bytes.clone()
    }
}

/// A disk in memory, shared so a test or the fault simulation can cut its power while a writer uses it.
#[derive(Clone, Debug, Default)]
pub struct Mem(pub Arc<Mutex<MemDisk>>);

impl Mem {
    /// A disk holding `bytes`, all durable: what a machine reads back after a restart.
    pub fn with(bytes: Vec<u8>) -> Mem {
        let durable = bytes.len();
        Mem(Arc::new(Mutex::new(MemDisk {
            bytes,
            durable,
            ..MemDisk::default()
        })))
    }

    fn disk(&self) -> std::sync::MutexGuard<'_, MemDisk> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl Storage for Mem {
    fn append(&mut self, bytes: &[u8]) -> R<()> {
        let mut d = self.disk();
        if d.off {
            return refuse("power-lost", "the disk has no power");
        }
        if let Some(budget) = d.write_budget {
            if bytes.len() > budget {
                d.bytes.extend_from_slice(&bytes[..budget]);
                d.write_budget = Some(0);
                return refuse(
                    "write-cut",
                    format!("{budget} of {} bytes written", bytes.len()),
                );
            }
            d.write_budget = Some(budget - bytes.len());
        }
        d.bytes.extend_from_slice(bytes);
        Ok(())
    }

    fn sync(&mut self) -> R<()> {
        let mut d = self.disk();
        if d.off {
            return refuse("power-lost", "the disk has no power");
        }
        d.syncs += 1;
        if d.stall_sync == Some(d.syncs) {
            while !d.off {
                drop(d);
                std::thread::yield_now();
                d = self.disk();
            }
            return refuse("power-lost", "the power was cut during the sync");
        }
        if d.fail_sync == Some(d.syncs) {
            d.lost_from = Some(d.durable);
            return refuse("sync-failed", format!("sync {} failed (EIO)", d.syncs));
        }
        if d.lost_from.is_none() {
            d.durable = d.bytes.len();
        }
        Ok(())
    }

    fn read(&mut self) -> R<Vec<u8>> {
        let d = self.disk();
        if d.off {
            return refuse("power-lost", "the disk has no power");
        }
        Ok(d.bytes.clone())
    }

    fn truncate(&mut self, len: u64) -> R<()> {
        let mut d = self.disk();
        if d.off {
            return refuse("power-lost", "the disk has no power");
        }
        let len = len as usize;
        d.bytes.truncate(len);
        d.durable = d.durable.min(len);
        Ok(())
    }
}

/// A log file on the machine's disk, held by an exclusive lock for as long as this lives (one writer per log).
/// A sync is `fdatasync` (`File::sync_data`; on macOS that is `F_FULLFSYNC`); a new file's directory is synced too.
#[derive(Debug)]
pub struct FileStore {
    file: File,
    path: PathBuf,
    failed: bool,
}

/// How often [`FileStore::open`] opens a log that is replaced between its open and its lock. A compaction replaces it
/// at most once in the moment between the two, so a second open finds it; past this many something else moves the file.
const OPENS_MOST: usize = 8;

impl FileStore {
    /// Opens or creates the log at `path` and takes its lock (`log-locked` while another process holds it). The lock
    /// is on the file, not on its name: a compaction (rule 9) may rename its copy over the log after this opened it and
    /// let the old file go before this locked it. So the lock counts only while `path` still names the file it is on;
    /// else the path is opened again, and refused `log-moved` when it is replaced every time ([`OPENS_MOST`]). Once it
    /// holds, only this store replaces the log, since a compaction needs the lock of the file it replaces.
    pub fn open(path: &Path) -> R<FileStore> {
        FileStore::open_seen(path, |_| {})
    }

    /// [`FileStore::open`], with `opened` run between each open and its lock (the tests replace the log there).
    fn open_seen(path: &Path, mut opened: impl FnMut(&File)) -> R<FileStore> {
        let io = |e: std::io::Error| Refusal {
            name: "log-io",
            detail: format!("{}: {e}", path.display()),
        };
        let mut new = false;
        for _ in 0..OPENS_MOST {
            new |= !path.exists();
            let file = OpenOptions::new()
                .read(true)
                .append(true)
                .create(true)
                .open(path)
                .map_err(io)?;
            opened(&file);
            if file.try_lock().is_err() {
                return refuse("log-locked", "another writer holds this log");
            }
            // From here on the store holds the lock, and every way out but the last lets it go by name (its drop).
            let store = FileStore {
                file,
                path: path.to_path_buf(),
                failed: false,
            };
            if !store.is_named().map_err(io)? {
                continue;
            }
            // A compacted copy a crash left unfinished (rule 9): the log and its cut file stand without it.
            match std::fs::remove_file(compact_path(path)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                _ => {}
            }
            if new {
                // A new file's name is only durable once its directory is synced.
                sync_dir(path).map_err(io)?;
            }
            return Ok(store);
        }
        refuse(
            "log-moved",
            format!(
                "{}: replaced each of the {OPENS_MOST} times it was opened",
                path.display()
            ),
        )
    }

    /// Whether the store's path names the file it holds.
    fn is_named(&self) -> std::io::Result<bool> {
        let named = match std::fs::metadata(&self.path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        let held = self.file.metadata()?;
        Ok((named.dev(), named.ino()) == (held.dev(), held.ino()))
    }

    fn io(&self, name: &'static str, e: std::io::Error) -> Refusal {
        Refusal {
            name,
            detail: format!("{}: {e}", self.path.display()),
        }
    }
}

/// Lets the lock go by name, not only by closing the file. The lock is the open file's, not this process's, and a
/// child that another thread is starting holds a copy of every descriptor until it runs its own program: for that
/// moment the closed log would still be locked, and the next open refused `log-locked` with no writer alive.
///
/// Unlocking frees the lock for every copy of the open file, so no copy may write: `file` is private and never cloned
/// or handed out, and a reader opens the path itself. Every write and sync borrows this store, so none is under way.
impl Drop for FileStore {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl Storage for FileStore {
    fn append(&mut self, bytes: &[u8]) -> R<()> {
        if self.failed {
            return refuse(
                "log-failed",
                "a sync failed on this file; it takes nothing more",
            );
        }
        self.file
            .write_all(bytes)
            .map_err(|e| self.io("write-failed", e))
    }

    fn sync(&mut self) -> R<()> {
        if self.failed {
            // Never retried: after a failed sync Linux marks the pages clean, and a retry "succeeds" with them gone.
            return refuse(
                "log-failed",
                "a sync failed on this file; it is never retried",
            );
        }
        self.file.sync_data().map_err(|e| {
            self.failed = true;
            self.io("sync-failed", e)
        })
    }

    fn read(&mut self) -> R<Vec<u8>> {
        let mut out = Vec::new();
        self.file
            .seek(SeekFrom::Start(0))
            .and_then(|_| self.file.read_to_end(&mut out))
            .map_err(|e| self.io("log-io", e))?;
        Ok(out)
    }

    fn read_from(&mut self, at: u64, max: usize) -> R<Vec<u8>> {
        let mut out = Vec::new();
        self.file
            .seek(SeekFrom::Start(at))
            .and_then(|_| (&self.file).take(max as u64).read_to_end(&mut out))
            .map_err(|e| self.io("log-io", e))?;
        Ok(out)
    }

    fn truncate(&mut self, len: u64) -> R<()> {
        if self.failed {
            return refuse(
                "log-failed",
                "a sync failed on this file; it takes nothing more",
            );
        }
        self.file.set_len(len).map_err(|e| self.io("log-io", e))
    }

    fn cut(&mut self) -> R<Option<At>> {
        Ok(read_cut(&self.path)?.map(|c| c.at))
    }

    fn compact(&mut self, p: Prepared) -> Result<(), (Refusal, bool)> {
        if self.failed || p.log != self.path {
            return Err((
                Refusal {
                    name: "log-cut-bad",
                    detail: "not this log's copy, or the log has failed".into(),
                },
                false,
            ));
        }
        match finish(&self.file, p) {
            Ok(file) => {
                self.file = file;
                Ok(())
            }
            Err((e, fatal)) => {
                self.failed |= fatal;
                Err((e, fatal))
            }
        }
    }
}

/// A log file only read ([`super::look`]): no lock is taken, and every write is refused.
pub(super) struct Look {
    file: File,
    path: PathBuf,
}

impl Look {
    /// The file is opened before its cut is read: a compaction writes its cut file before it puts the compacted log in
    /// place, so the cut read afterwards is never older than the opened file's hole.
    pub(super) fn open(path: &Path) -> R<Look> {
        let file = File::open(path).map_err(|e| Refusal {
            name: "log-io",
            detail: format!("{}: {e}", path.display()),
        })?;
        let path = path.to_path_buf();
        Ok(Look { file, path })
    }

    fn refused<T>(&self) -> R<T> {
        let path = self.path.display();
        refuse("log-read-only", format!("{path}: opened to be read"))
    }
}

impl Storage for Look {
    fn append(&mut self, _: &[u8]) -> R<()> {
        self.refused()
    }

    fn sync(&mut self) -> R<()> {
        self.refused()
    }

    fn read(&mut self) -> R<Vec<u8>> {
        self.read_from(0, usize::MAX)
    }

    fn read_from(&mut self, at: u64, max: usize) -> R<Vec<u8>> {
        let mut out = Vec::new();
        self.file
            .seek(SeekFrom::Start(at))
            .and_then(|_| (&self.file).take(max as u64).read_to_end(&mut out))
            .map_err(|e| Refusal {
                name: "log-io",
                detail: format!("{}: {e}", self.path.display()),
            })?;
        Ok(out)
    }

    fn truncate(&mut self, _: u64) -> R<()> {
        self.refused()
    }

    fn cut(&mut self) -> R<Option<At>> {
        Ok(read_cut(&self.path)?.map(|c| c.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("log-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A child being started holds a copy of the log's descriptor until it runs its own program; `try_clone` makes the
    /// same copy. A dropped store lets its lock go while the copy is still open.
    #[test]
    fn a_dropped_log_is_unlocked_while_a_starting_child_still_holds_a_copy() {
        let dir = scratch("unlock");
        let path = dir.join("log");
        let store = FileStore::open(&path).unwrap();
        let copy = store.file.try_clone().unwrap();
        assert_eq!(FileStore::open(&path).unwrap_err().name, "log-locked");
        drop(store);
        let again = FileStore::open(&path).expect("no writer holds it");
        // The old copy's end does not touch the new writer's lock.
        drop(copy);
        assert_eq!(FileStore::open(&path).unwrap_err().name, "log-locked");
        drop(again);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One writer at a time: a second is refused for as long as the first lives, however often it asks, after a failed
    /// sync too and on whichever thread the first is. It gets the log once the first is gone, by a panic too, and
    /// finds every byte the first wrote.
    #[test]
    fn a_second_writer_is_refused_until_the_first_is_dropped() {
        let dir = scratch("writers");
        let path = dir.join("log");
        let refused = || {
            for _ in 0..3 {
                assert_eq!(FileStore::open(&path).unwrap_err().name, "log-locked");
            }
        };
        let mut first = FileStore::open(&path).unwrap();
        refused();
        first.append(b"one").unwrap();
        first.sync().unwrap();
        refused();
        first.failed = true;
        assert_eq!(first.append(b"no").unwrap_err().name, "log-failed");
        refused();
        let (up, seen) = std::sync::mpsc::channel();
        let (go, told) = std::sync::mpsc::channel::<()>();
        let writer = std::thread::spawn(move || {
            let mut store = first;
            store.file.write_all(b"two").unwrap();
            up.send(()).unwrap();
            told.recv().unwrap();
            panic!("the writer's thread ends in a panic");
        });
        seen.recv().unwrap();
        refused();
        go.send(()).unwrap();
        assert!(writer.join().is_err());
        let mut second = FileStore::open(&path).expect("the first is gone");
        assert_eq!(second.read().unwrap(), b"onetwo");
        refused();
        drop(second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What `store`'s compaction does to the log's name (rule 9): a locked copy with the same bytes is renamed over it,
    /// and the store goes on with the copy and closes the old file.
    fn compacted(store: &mut FileStore) {
        let bytes = store.read().unwrap();
        let tmp = compact_path(&store.path);
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create_new(true)
            .open(&tmp)
            .unwrap();
        file.try_lock().unwrap();
        file.write_all(&bytes).unwrap();
        store
            .compact(Prepared {
                file,
                tmp,
                log: store.path.clone(),
                cut: crate::log::compact::Cut::default(),
                upto: At {
                    offset: bytes.len() as u64,
                    ..At::default()
                },
            })
            .unwrap();
    }

    /// A compaction between a second writer's open and its lock: the old file is let go, and the second writer's lock
    /// on it is free to take, but no path names it. It is refused while the first writer lives, and gets the log the
    /// path names once the first is gone.
    #[test]
    fn a_log_compacted_between_the_open_and_the_lock_is_not_opened_beside_its_writer() {
        let dir = scratch("swap");
        let path = dir.join("log");
        let mut first = FileStore::open(&path).unwrap();
        first.append(b"one").unwrap();
        let mut opens = 0;
        let second = FileStore::open_seen(&path, |_| {
            opens += 1;
            if opens == 1 {
                compacted(&mut first);
            }
        });
        assert_eq!(second.map(|_| ()).unwrap_err().name, "log-locked");
        assert_eq!(opens, 2, "opened again, and only once");
        first.append(b"two").unwrap();

        let mut first = Some(first);
        let mut second = FileStore::open_seen(&path, |_| {
            if let Some(mut f) = first.take() {
                compacted(&mut f);
            }
        })
        .expect("the first writer is gone");
        second.append(b"three").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"onetwothree");
        drop(second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A log that something replaces at every open is refused by name after a bounded number of tries.
    #[test]
    fn a_log_replaced_at_every_open_is_refused_by_name() {
        let dir = scratch("moved");
        let path = dir.join("log");
        let other = dir.join("other");
        let mut opens = 0;
        let store = FileStore::open_seen(&path, |_| {
            opens += 1;
            std::fs::write(&other, b"another").unwrap();
            std::fs::rename(&other, &path).unwrap();
        });
        assert_eq!(store.map(|_| ()).unwrap_err().name, "log-moved");
        assert_eq!(opens, OPENS_MOST);
        assert!(FileStore::open(&path).is_ok(), "no lock is left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An open that fails after it took the lock lets the lock go by name too: a copy of its descriptor in a child
    /// being started does not hold the next open off.
    #[test]
    fn a_failed_open_leaves_no_lock_while_a_starting_child_still_holds_a_copy() {
        let dir = scratch("failed-open");
        let path = dir.join("log");
        // A leftover compacted copy that cannot be removed: a folder stands there.
        std::fs::create_dir(compact_path(&path)).unwrap();
        let mut copy = None;
        let store = FileStore::open_seen(&path, |f| copy = Some(f.try_clone().unwrap()));
        assert_eq!(store.map(|_| ()).unwrap_err().name, "log-io");
        std::fs::remove_dir(compact_path(&path)).unwrap();
        assert!(FileStore::open(&path).is_ok(), "no writer holds it");
        drop(copy);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
