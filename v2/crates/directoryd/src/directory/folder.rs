//! An object store in a folder, for one machine with no object store (a test machine, a laptop): each object a file
//! at its key, its ETag the SHA-256 of its bytes. A conditional write holds an exclusive lock on its key's lock file
//! ([`LOCKS`]) from its read to its rename, so its condition holds across processes too (O9, #2828: two processes
//! on one machine stand in for two machines, and the directory's claim is decided here); a fleet uses the real store
//! ([`super::s3::S3`]). As in an object store, writes of different keys never wait for each other (#8031): one lock for
//! the whole folder made a world's archiver wait out its shipper's and its stream backup's slow durable writes. Moved
//! here from `supervisor` (O20b, #3523), so the directory's own program can ship its stores to a folder too;
//! `supervisor::folder` names it still.
//!
//! **A key may continue another** (`a/b` and `a/b/c`: a history's day and its hours, `replica::history::events`), as in
//! a bucket, whose keys are only names (#9579). A folder cannot hold a file and a folder under one name, so an object
//! whose key others continue lies inside that folder as [`OWN`], whichever of them came first; every call names it by
//! its own key. An object already there as a file is moved in by the first write that needs the folder, in one step
//! ([`Folder::make_folder`]): a reader, a writer or a listing in another process finds it at every moment. A folder
//! with none of these keys looks as it always did.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::store::{Object, R, Store, When, refuse};
use replica::encode::to_hex;
use replica::ids::sha256;

/// The folder's lock files, beside its keys: a key's conditional write holds the one its key's SHA-256 names
/// ([`lock_name`]). The first three hex digits of it, so at most 4,096 files however many keys the folder holds; two
/// keys share one only by chance, one in 4,096.
pub const LOCKS: &str = ".locks";

/// The lock file of `key`'s conditional writes, under the folder ([`LOCKS`]).
pub fn lock_name(key: &str) -> String {
    format!("{LOCKS}/{}", &to_hex(&sha256(key.as_bytes()))[..3])
}

/// The file, inside the folder of its name, of an object whose key other keys continue. No key has it as a part
/// (`put` refuses one).
pub const OWN: &str = ".object";

pub struct Folder {
    root: PathBuf,
    reachable: AtomicBool,
}

impl Folder {
    /// The folder at `root`, made if it is not there.
    pub fn new(root: PathBuf) -> Folder {
        let _ = std::fs::create_dir_all(&root);
        Folder {
            root,
            reachable: AtomicBool::new(true),
        }
    }

    /// Takes the folder out of reach (and back), as a store out of reach is: every call is then refused.
    pub fn set_reachable(&self, reachable: bool) {
        self.reachable.store(reachable, Ordering::SeqCst);
    }

    /// Every key under `prefix`, in order (the bucket's names).
    pub fn keys(&self, prefix: &str) -> Vec<String> {
        fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for e in entries.flatten() {
                let path = e.path();
                if dir == root && e.file_name() == LOCKS {
                    continue;
                }
                // The object of the folder's own name, whose key the keys beside it continue.
                let named = if dir != root && e.file_name() == OWN {
                    dir
                } else {
                    path.as_path()
                };
                if path.is_dir() {
                    walk(root, &path, out);
                } else if let Ok(rel) = named.strip_prefix(root) {
                    let key = rel.to_string_lossy().into_owned();
                    if !key.starts_with('.') && !key.ends_with(".new") {
                        out.push(key);
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &self.root, &mut out);
        out.retain(|k| k.starts_with(prefix));
        out.sort();
        out
    }

    fn reach(&self) -> R<()> {
        if self.reachable.load(Ordering::SeqCst) && self.root.is_dir() {
            Ok(())
        } else {
            refuse("store-unreachable", format!("{}", self.root.display()))
        }
    }

    /// Where `key`'s object is written: at its key, or inside the folder that stands there for the keys that continue
    /// it. A folder once there stays, so an answer inside one holds.
    fn place(&self, key: &str) -> PathBuf {
        let path = self.root.join(key);
        if path.is_dir() { path.join(OWN) } else { path }
    }

    /// The key that `key` continues whose object is a file where `key` needs a folder, if there is one.
    fn in_the_way<'a>(&self, key: &'a str) -> Option<&'a str> {
        key.match_indices('/')
            .map(|(at, _)| &key[..at])
            .find(|k| self.root.join(k).is_file())
    }

    /// The lock of `key`'s writes ([`LOCKS`]), held until the file is dropped.
    fn lock(&self, key: &str) -> R<std::fs::File> {
        let name = lock_name(key);
        std::fs::create_dir_all(self.root.join(LOCKS))
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(self.root.join(&name))
            })
            .and_then(|f| f.lock().map(|()| f))
            .or_else(|e| refuse("store-error", format!("{name}: {e}")))
    }

    /// Moves `key`'s object, a file, into a folder of its name ([`OWN`]), under its lock: the folder is made aside with
    /// a second name of the same file in it, then the two change places in one step. So the object is found at every
    /// moment, and a crash leaves it as it was or moved. The caller holds no other lock.
    fn make_folder(&self, key: &str) -> R<()> {
        let _lock = self.lock(key)?;
        let path = self.root.join(key);
        // Under the lock's own name: no other move makes it meanwhile, and a listing never sees it.
        let aside = self.root.join(format!("{}.folder", lock_name(key)));
        let moved = clear(&aside)
            .and_then(|()| std::fs::create_dir(&aside))
            .and_then(|()| std::fs::hard_link(&path, aside.join(OWN)))
            .and_then(|()| synced(&aside))
            .and_then(|()| exchange(&aside, &path))
            .and_then(|()| path.parent().map_or(Ok(()), synced));
        // The file's first name now, or the folder of a move that did not happen.
        let cleared = clear(&aside);
        match moved.and(cleared) {
            Ok(()) => Ok(()),
            // Deleted meanwhile, or moved by another writer before this one had the lock: nothing is in the way.
            Err(_) if !path.is_file() => Ok(()),
            Err(e) => refuse("store-error", format!("{key}: {e}")),
        }
    }
}

/// Two names of one file system change places in one step (Linux and macOS): at every moment each is one of the two.
fn exchange(a: &Path, b: &Path) -> std::io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE).map_err(|e| {
        let e = std::io::Error::from(e);
        std::io::Error::new(
            e.kind(),
            format!("a file and a folder did not change places in one step: {e}"),
        )
    })
}

/// Takes away the file, or the folder and what is in it, at `path`; none there is no failure.
fn clear(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(_) if path.is_dir() => std::fs::remove_dir_all(path),
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn synced(dir: &Path) -> std::io::Result<()> {
    std::fs::File::open(dir)?.sync_all()
}

impl Store for Folder {
    fn get(&self, key: &str) -> R<Option<Object>> {
        self.reach()?;
        let path = self.root.join(key);
        // The file first, then inside the folder: an object being moved in is one or the other at every moment.
        let read = std::fs::read(&path).or_else(|e| match e.kind() {
            ErrorKind::IsADirectory => std::fs::read(path.join(OWN)),
            _ => Err(e),
        });
        match read {
            Ok(bytes) => Ok(Some(Object {
                etag: to_hex(&sha256(&bytes)),
                bytes,
            })),
            // A key that continues an object's, with no folder there yet, has none.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Ok(None)
            }
            Err(e) => refuse("store-error", format!("{key}: {e}")),
        }
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.reach()?;
        if key.split('/').any(|part| part == OWN) {
            return refuse("store-error", format!("{key}: {OWN} is no key's part"));
        }
        loop {
            // One lock at a time: two writers that move each other's objects never wait for each other.
            while let Some(shorter) = self.in_the_way(key) {
                self.make_folder(shorter)?;
            }
            // Held until this key is written or refused: no other process writes it between our read and our rename.
            let _lock = self.lock(key)?;
            let now = self.get(key)?.map(|o| o.etag);
            match (when, now.as_deref()) {
                (When::Absent, None) => {}
                (When::Is(e), Some(n)) if e == n => {}
                _ => {
                    return refuse(
                        "precondition-failed",
                        format!("{key}: asked {when:?}, the folder holds {now:?}"),
                    );
                }
            }
            let path = self.place(key);
            // `.new` after the whole name: keys that differ only past a dot (`a/b`, `a/b.x`) never share one.
            let tmp = {
                let mut name = path.clone().into_os_string();
                name.push(".new");
                PathBuf::from(name)
            };
            let wrote = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| crate::durable::replace(&path, &tmp, bytes));
            match wrote {
                Ok(()) => return Ok(to_hex(&sha256(bytes))),
                // Since this looked, a write of a longer key made the folder here, or one of a shorter key a file on
                // the way (neither waits for this key's lock): once more, to where the object now belongs. A folder
                // stays, so this ends.
                Err(_) if self.place(key) != path || self.in_the_way(key).is_some() => {
                    let _ = std::fs::remove_file(&tmp);
                }
                Err(e) => return refuse("store-error", format!("{key}: {e}")),
            }
        }
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.reach()?;
        Ok(self.keys(prefix))
    }

    fn delete(&self, key: &str) -> R<()> {
        self.reach()?;
        let path = self.root.join(key);
        // The file, or the one inside the folder of its name: never the folder, which holds other keys' objects.
        let gone = std::fs::remove_file(&path).or_else(|e| {
            if path.is_dir() {
                std::fs::remove_file(path.join(OWN))
            } else {
                Err(e)
            }
        });
        match gone {
            Ok(()) => Ok(()),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(()),
            Err(e) => refuse("store-error", format!("{key}: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::store::Memory;
    use super::*;

    /// #8031: a key's conditional write waits for a write of its own key only, never for another key's, as in an
    /// object store: a slow durable write of one key held the whole folder's lock and stalled every other writer.
    #[test]
    fn a_write_waits_for_its_own_keys_lock_only() {
        let dir =
            std::env::temp_dir().join(format!("directoryd-folder-locks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = std::sync::Arc::new(Folder::new(dir.clone()));
        let (held, other) = ("held", "other");
        assert_ne!(
            lock_name(held),
            lock_name(other),
            "the two keys' locks differ"
        );
        // Another process's write of `held`, mid-way: its lock is taken.
        std::fs::create_dir_all(dir.join(LOCKS)).unwrap();
        let lock = std::fs::File::create(dir.join(lock_name(held))).unwrap();
        lock.lock().unwrap();
        store
            .put(other, b"one", When::Absent)
            .expect("another key is written meanwhile");
        let (tx, rx) = std::sync::mpsc::channel();
        let writer = {
            let store = std::sync::Arc::clone(&store);
            std::thread::spawn(move || tx.send(store.put(held, b"two", When::Absent)).unwrap())
        };
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(300))
                .is_err(),
            "the held key's write waits"
        );
        lock.unlock().unwrap();
        rx.recv()
            .unwrap()
            .expect("and is written once the lock is free");
        writer.join().unwrap();
        assert_eq!(
            store.keys(""),
            ["held", "other"],
            "the lock files are not keys"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("directoryd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// The keys of `store` and their bytes, each read by the name the listing gives.
    fn held(store: &dyn Store) -> Vec<(String, Vec<u8>)> {
        store
            .list("")
            .unwrap()
            .into_iter()
            .map(|k| {
                let o = store.get(&k).unwrap().unwrap_or_else(|| panic!("{k}"));
                (k, o.bytes)
            })
            .collect()
    }

    const DAY: &str = "h/w/history/everyone/events/00020810";
    const HOUR: &str = "h/w/history/everyone/events/00020810/00";

    /// #9579: a history's day and an hour of it, whose key continues the day's, in either order: every call answers as
    /// a bucket does ([`Memory`]). Before, the second of the two was `store-error`, and the archiver ended there.
    #[test]
    fn i9579_a_key_and_one_that_continues_it_are_two_objects_in_either_order() {
        for (first, second) in [(DAY, HOUR), (HOUR, DAY)] {
            let dir = scratch("folder-orders");
            let (folder, bucket) = (Folder::new(dir.clone()), Memory::default());
            let both: [&dyn Store; 2] = [&folder, &bucket];
            let mut said = Vec::new();
            for s in both {
                let mut out = Vec::new();
                out.push(format!("{:?}", s.put(first, b"one", When::Absent)));
                // The other key has no object yet: none is read, listed or deleted, and a replace is refused.
                out.push(format!("{:?}", s.get(second)));
                out.push(format!("{:?}", s.list(DAY)));
                out.push(format!("{:?}", s.delete(second)));
                out.push(format!(
                    "{:?}",
                    s.put(second, b"x", When::Is("e")).map_err(|e| e.name)
                ));
                out.push(format!("{:?}", s.put(second, b"two", When::Absent)));
                out.push(format!(
                    "{:?}",
                    s.put(second, b"x", When::Absent).map_err(|e| e.name)
                ));
                out.push(format!(
                    "{:?}",
                    s.put(first, b"x", When::Absent).map_err(|e| e.name)
                ));
                out.push(format!("{:?}", held(s)));
                // Each is replaced on its own ETag, and deleted alone.
                for key in [first, second] {
                    let etag = s.get(key).unwrap().unwrap().etag;
                    out.push(format!("{:?}", s.put(key, b"again", When::Is(&etag))));
                    out.push(format!(
                        "{:?}",
                        s.put(key, b"x", When::Is(&etag)).map_err(|e| e.name)
                    ));
                }
                out.push(format!("{:?}", held(s)));
                out.push(format!("{:?}", s.delete(first)));
                out.push(format!("{:?} {:?}", s.get(first), held(s)));
                out.push(format!("{:?}", s.put(first, b"back", When::Absent)));
                out.push(format!("{:?}", held(s)));
                out.push(format!("{:?} {:?}", s.delete(second), held(s)));
                said.push(out);
            }
            assert_eq!(said[0], said[1], "{first} first");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// #9579: a bucket's history copied into a folder store, in the listing's order and the other way round, has the
    /// bucket's keys under every prefix, and its bytes.
    #[test]
    fn i9579_a_copy_of_a_buckets_history_lists_and_reads_the_same_keys() {
        let bucket = Memory::default();
        for day in 20_810..20_813 {
            let day = format!("h/w/history/everyone/events/{day:08}");
            bucket.put(&day, day.as_bytes(), When::Absent).unwrap();
            for hour in [0, 7, 23] {
                let hour = format!("{day}/{hour:02}");
                bucket.put(&hour, hour.as_bytes(), When::Absent).unwrap();
            }
        }
        // Three deep, a name that sorts before `/`, and a history with no hours.
        for k in [
            "a",
            "a/b",
            "a/b/c",
            "a/b-c",
            "a.x",
            "h/w/history/everyone/counts/day/00020810",
        ] {
            bucket.put(k, k.as_bytes(), When::Absent).unwrap();
        }
        let mut keys = bucket.list("").unwrap();
        for _ in 0..2 {
            let dir = scratch("folder-copy");
            let folder = Folder::new(dir.clone());
            for k in &keys {
                let o = bucket.get(k).unwrap().unwrap();
                assert_eq!(folder.put(k, &o.bytes, When::Absent), Ok(o.etag), "{k}");
            }
            assert_eq!(held(&folder), held(&bucket));
            for prefix in [
                "a",
                "a/",
                "a/b",
                "a/b/",
                DAY,
                "h/w/history/everyone/events/00020810/",
                "h/",
            ] {
                assert_eq!(folder.list(prefix), bucket.list(prefix), "under {prefix}");
            }
            std::fs::remove_dir_all(&dir).unwrap();
            keys.reverse();
        }
    }

    /// #9579: a folder store from before: its objects are files at their keys. They read as they did; a day's becomes
    /// one inside its folder when its first hour comes, with the same bytes, also where an earlier move was cut off.
    #[test]
    fn i9579_a_store_from_before_reads_and_takes_the_hours_of_its_days() {
        let dir = scratch("folder-before");
        std::fs::create_dir_all(dir.join(DAY).parent().unwrap()).unwrap();
        std::fs::write(dir.join(DAY), b"the day").unwrap();
        std::fs::write(dir.join("h/w/record"), b"a record").unwrap();
        // What a move killed before its one step leaves: the folder aside, with the object's second name in it.
        let aside = dir.join(format!("{}.folder", lock_name(DAY)));
        std::fs::create_dir_all(&aside).unwrap();
        std::fs::hard_link(dir.join(DAY), aside.join(OWN)).unwrap();
        let store = Folder::new(dir.clone());
        let before = vec![
            (DAY.to_owned(), b"the day".to_vec()),
            ("h/w/record".to_owned(), b"a record".to_vec()),
        ];
        assert_eq!(held(&store), before);
        store.put(HOUR, b"an hour", When::Absent).unwrap();
        let mut after = before;
        after.insert(1, (HOUR.to_owned(), b"an hour".to_vec()));
        assert_eq!(held(&store), after);
        assert!(!aside.exists(), "nothing of the move is left");
        assert_eq!(std::fs::read(dir.join("h/w/record")).unwrap(), b"a record");
        // And killed after it: the object's first name is left aside.
        std::fs::write(&aside, b"the day").unwrap();
        let day = store.get(DAY).unwrap().unwrap();
        store
            .put(DAY, b"the day, longer", When::Is(&day.etag))
            .unwrap();
        after[0].1 = b"the day, longer".to_vec();
        assert_eq!(held(&store), after);
        // The name an object lies under is no key's own.
        let refused = store.put(&format!("{DAY}/{OWN}"), b"x", When::Absent);
        assert_eq!(refused.unwrap_err().name, "store-error");
        assert_eq!(held(&store), after);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// #9579: a day that stands is read and listed at every moment while its first hour comes, by other processes (each
    /// a store of its own: the locks are the files').
    #[test]
    fn i9579_an_object_is_never_missing_while_it_moves_into_its_folder() {
        const DAYS: usize = 100;
        let dir = scratch("folder-moving");
        let day = |n: usize| format!("events/{n:08}");
        let store = Folder::new(dir.clone());
        for n in 0..DAYS {
            store.put(&day(n), b"day", When::Absent).unwrap();
        }
        let done = AtomicBool::new(false);
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    let reader = Folder::new(dir.clone());
                    while !done.load(Ordering::SeqCst) {
                        for n in 0..DAYS {
                            let o = reader.get(&day(n)).expect("reads").expect("there");
                            assert_eq!(o.bytes, b"day");
                        }
                    }
                });
            }
            s.spawn(|| {
                let reader = Folder::new(dir.clone());
                while !done.load(Ordering::SeqCst) {
                    let days = reader.list("events/").expect("lists");
                    let days = days.iter().filter(|k| k.len() == day(0).len()).count();
                    assert_eq!(days, DAYS, "every day is listed");
                }
            });
            // Two writers bring the hours, each day's two at once.
            let writers: Vec<_> = (0..2)
                .map(|hour| {
                    let (dir, day) = (&dir, &day);
                    s.spawn(move || {
                        let writer = Folder::new(dir.clone());
                        for n in 0..DAYS {
                            writer
                                .put(&format!("{}/{hour:02}", day(n)), b"hour", When::Absent)
                                .expect("the hour is written");
                        }
                    })
                })
                .collect();
            let wrote: Vec<_> = writers.into_iter().map(|w| w.join()).collect();
            done.store(true, Ordering::SeqCst);
            assert!(wrote.iter().all(Result::is_ok));
        });
        assert_eq!(store.keys("").len(), 3 * DAYS);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// #9579: the conditions hold on a day and on its hour with writers of both at once, from nothing: one creates each
    /// of them, and no replace is lost.
    #[test]
    fn i9579_the_conditions_hold_on_a_day_and_its_hour_with_writers_at_once() {
        const ROUNDS: usize = 20;
        const EACH: usize = 5;
        let dir = scratch("folder-writers");
        std::fs::create_dir_all(&dir).unwrap();
        // Adds one to the number at `key`, creating it at 1, as the store's users do: read, then write on what was read.
        let add = |store: &Folder, key: &str| {
            loop {
                let now = store.get(key).expect("reads");
                let n: u64 = now.as_ref().map_or(0, |o| {
                    std::str::from_utf8(&o.bytes).unwrap().parse().unwrap()
                });
                let when = now.as_ref().map_or(When::Absent, |o| When::Is(&o.etag));
                match store.put(key, (n + 1).to_string().as_bytes(), when) {
                    Ok(_) => return,
                    Err(e) => assert_eq!(e.name, "precondition-failed", "{e:?}"),
                }
            }
        };
        for round in 0..ROUNDS {
            let keys = [format!("{round}/day"), format!("{round}/day/00")];
            let start = std::sync::Barrier::new(4);
            std::thread::scope(|s| {
                for writer in 0..4 {
                    let (dir, keys, start, add) = (&dir, &keys, &start, &add);
                    s.spawn(move || {
                        let store = Folder::new(dir.clone());
                        start.wait();
                        for _ in 0..EACH {
                            add(&store, &keys[writer % 2]);
                        }
                    });
                }
            });
            let store = Folder::new(dir.clone());
            for k in &keys {
                let o = store.get(k).unwrap().expect("there");
                assert_eq!(o.bytes, (2 * EACH).to_string().as_bytes(), "{k}");
            }
            assert_eq!(store.list(&keys[0]).unwrap(), keys);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
