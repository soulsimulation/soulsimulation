//! What waits to go to the public store, sent again until it is there.

use super::*;

/// The public keys whose copy in the export directory may differ from the store's (#5485), in a file beside it
/// (`history.pending`). A key is added, and synced, before its store write, and stays while its copy is not placed. A
/// start reads the file before it writes anything, then copies from the store only the keys it lists and the ones
/// missing from the export directory ([`Again::restore_public`]), not the whole public history: a world killed (or a
/// machine cut off) between a store write and its copy has that key listed, and so has one whose copy failed. A file
/// that is not a complete list (none yet, or a write of it that failed) has the start copy every key, and so has every
/// [`PENDING_STARTS`]th start and one a week after the last whole copy; the list is complete again from that start on.
/// One archiver thread writes it at a time ([`Again`]): a key's line, store write and copy never interleave with
/// another's.
pub(super) struct Pending {
    pub(super) path: PathBuf,
    pub(super) state: std::sync::Mutex<PendingState>,
}

pub(super) struct PendingState {
    /// Starts since the last whole copy, this one counted, and that copy's time (Unix seconds): the first line's.
    pub(super) starts: u64,
    pub(super) since: u64,
    /// The thread that writes the list (debug builds check that it is one).
    #[cfg(debug_assertions)]
    pub(super) writer: Option<std::thread::ThreadId>,
    /// The keys the last run left pending, kept until this start has copied them; `None` when its file was not a
    /// complete list.
    pub(super) before: Option<std::collections::BTreeSet<String>>,
    /// Whether this start's copy has run: from then on the file is a complete list.
    pub(super) restored: bool,
    /// The keys whose copy is not placed in this run: from the line written before the store write until the newest
    /// copy is placed, and kept when the store write or copy failed.
    pub(super) failed: std::collections::BTreeSet<String>,
    /// #10197: those of `failed` that are files of large grounds and whose copy the directory did not take, the longest
    /// waiting first, until they are copied again ([`Again::grounds_again`]).
    grounds: std::collections::VecDeque<String>,
    /// Bytes appended since the file was last written whole.
    pub(super) appended: u64,
    /// An append or a whole write failed: the file is not a complete list until it is next written whole.
    pub(super) lost: bool,
    /// #8031: each pending key's newest write, numbered from `writes`; a copy takes its key off the list only when it
    /// is that write's (a copy of older bytes placed while newer ones are being stored leaves it on).
    pub(super) newest: std::collections::BTreeMap<String, u64>,
    pub(super) writes: u64,
}

impl Pending {
    pub(super) fn open(path: PathBuf) -> Pending {
        Self::opened(path, unix_s())
    }
    /// [`Pending::open`] at Unix second `now`.
    pub(super) fn opened(path: PathBuf, now: u64) -> Pending {
        let listed = std::fs::read_to_string(&path).ok().and_then(|text| {
            let mut lines = text.lines();
            let mut first = lines.next()?.split(' ');
            if first.next() != Some(PENDING_FORMAT) {
                return None;
            }
            let starts = first.next()?.parse::<u64>().ok()?;
            let since = first.next()?.parse::<u64>().ok()?;
            let keys = lines.filter(|l| !l.is_empty()).map(str::to_owned).collect();
            Some((starts + 1, since, keys))
        });
        // A list that is not complete, or one due a whole copy, copies every key; the count starts again after it.
        let (starts, since, before) = match listed {
            Some((starts, since, keys))
                if starts < PENDING_STARTS && now.saturating_sub(since) < PENDING_AGE_S =>
            {
                (starts, since, Some(keys))
            }
            _ => (0, now, None),
        };
        Pending {
            path,
            state: std::sync::Mutex::new(PendingState {
                starts,
                since,
                #[cfg(debug_assertions)]
                writer: None,
                before,
                restored: false,
                failed: std::collections::BTreeSet::new(),
                grounds: std::collections::VecDeque::new(),
                appended: 0,
                lost: false,
                newest: std::collections::BTreeMap::new(),
                writes: 0,
            }),
        }
    }
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, PendingState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// What is pending, the last run's and this one's failures, or `None` when every key is to be copied.
    pub(super) fn before(&self) -> Option<std::collections::BTreeSet<String>> {
        let s = self.lock();
        let last = if s.restored {
            Some(std::collections::BTreeSet::new())
        } else {
            s.before.clone()
        };
        last.map(|mut keys| {
            keys.extend(s.failed.iter().cloned());
            keys
        })
    }
    /// Before the store write of public `key`: its line appended and synced, so no power cut leaves the store holding
    /// bytes the list does not name.
    pub(super) fn begin(&self, key: &str) -> u64 {
        let mut s = self.lock();
        #[cfg(debug_assertions)]
        {
            let here = std::thread::current().id();
            debug_assert_eq!(
                *s.writer.get_or_insert(here),
                here,
                "one archiver thread writes history.pending"
            );
        }
        // Pending in memory too until its newest copy is placed (#8031): a whole write of the file by another key's
        // `placed`, on the copier's thread, keeps this key's line while its store write and copy are under way.
        s.failed.insert(key.to_owned());
        s.writes += 1;
        let write = s.writes;
        s.newest.insert(key.to_owned(), write);
        let line = format!("{key}\n");
        let appended = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| {
                f.write_all(line.as_bytes())?;
                f.sync_data()
            });
        match appended {
            Ok(()) => s.appended += line.len() as u64,
            // Kept in memory and the file written whole with it, before its store write.
            Err(_) => self.rewrite(&mut s),
        }
        write
    }
    /// The number of `key`'s newest write in this run ([`Pending::begin`]), 0 if none is pending.
    pub(super) fn newest(&self, key: &str) -> u64 {
        self.lock().newest.get(key).copied().unwrap_or(0)
    }
    /// Each of `keys` is about to be placed otherwise than the store has it (#12168): written down first, all at once.
    fn may_differ(&self, keys: &[String]) {
        if !keys.is_empty() {
            let mut s = self.lock();
            s.failed.extend(keys.iter().cloned());
            self.rewrite(&mut s);
        }
    }
    /// `key`'s store write or copy failed: it stays pending.
    pub(super) fn failed(&self, key: &str) {
        self.lock().failed.insert(key.to_owned());
    }
    /// The copy of `key`, a large ground's file, was not taken: it is copied again ([`Again::grounds_again`]).
    fn ground_failed(&self, key: &str) {
        let mut s = self.lock();
        if !s.grounds.iter().any(|k| k == key) {
            s.grounds.push_back(key.to_owned());
        }
    }
    /// The files of large grounds to be copied again now, at most [`GROUNDS_AGAIN`], each with its newest write.
    pub(super) fn grounds_again(&self) -> Vec<(String, u64)> {
        let mut s = self.lock();
        let now = s.grounds.len().min(GROUNDS_AGAIN);
        let keys: Vec<String> = s.grounds.drain(..now).collect();
        keys.into_iter()
            .map(|k| {
                let write = s.newest.get(&k).copied().unwrap_or(0);
                (k, write)
            })
            .collect()
    }
    /// `key`'s copy of its write `write` is placed: off the list unless a newer write of it has begun. Every other key
    /// between its line and its copy is in `failed`, so the file may be written whole here. A key with no write in
    /// flight is taken off whatever `write` its copy names (#8488): a start's copy hands the write number it read, and
    /// the copier may have placed that write meanwhile and forgotten it; the store's bytes are then the ones placed.
    pub(super) fn placed(&self, key: &str, write: u64) {
        let mut s = self.lock();
        if s.newest.get(key).is_none_or(|&newest| newest == write) {
            s.failed.remove(key);
            s.newest.remove(key);
        }
        if s.lost || s.appended > PENDING_MOST {
            self.rewrite(&mut s);
        }
    }
    /// The start's copy is done: what the last run left is placed.
    pub(super) fn restored(&self) {
        let mut s = self.lock();
        s.restored = true;
        s.before = None;
        self.rewrite(&mut s);
    }
    /// The file written whole with what is still pending (every such key is in memory too), its first line only once
    /// it is a complete list. A whole write that fails takes the file away (best effort): an append after that starts
    /// a file with no first line, so no list that misses a key is ever taken as complete.
    fn rewrite(&self, s: &mut PendingState) {
        let mut text = String::new();
        if s.restored || s.before.is_some() {
            text.push_str(&format!("{PENDING_FORMAT} {} {}\n", s.starts, s.since));
        }
        for key in s.before.iter().flatten().chain(&s.failed) {
            text.push_str(key);
            text.push('\n');
        }
        match view_out::write_whole(&self.path, text.as_bytes()) {
            Ok(()) => (s.appended, s.lost) = (0, false),
            Err(_) => {
                let _ = std::fs::remove_file(&self.path);
                s.lost = true;
            }
        }
    }
}

/// The archiver's store: each public key's write mirrored into the export directory. Its clones share one [`Pending`]
/// list, which one archiver thread writes at a time (the archive's open, then its loop, on the thread [`archiving`]
/// starts): a key's line and its store write never interleave with another key's. Debug builds check it. A served
/// world's copies are placed on their own thread ([`Again::copying`]); a key stays listed until its newest copy is.
#[derive(Clone)]
pub(super) struct Again {
    pub(super) store: Under<Bucket>,
    pub(super) public: PathBuf,
    pub(super) header: Vec<u8>,
    /// The keys a start copies again ([`Pending`]), in `<public>.pending`.
    pub(super) pending: Arc<Pending>,
    /// The thread that places the copies, once [`Again::copying`]; else each is placed in its write.
    pub(super) copier: Option<Arc<Copier>>,
    /// Asks whether this world still holds its claim ([`Again::still_ours`]); none in tests that have no claim.
    pub(super) ours: Option<Arc<std::sync::Mutex<directoryd::backup::May>>>,
    pub(super) unknown: Arc<std::sync::Mutex<Unknown>>,
}

/// #12168: the days' lists of minutes in the export directory while a world that starts does not know yet what they lack.
/// Its archiver finds that out on its own thread, after the claim and with the store's answers, and the world listens
/// before: a list that lacks a minute would have a page show the one before it under that minute's time.
#[derive(Default)]
pub(super) struct Unknown {
    /// From before the world listens ([`Again::claimed`]) until the store's lists say it ([`Again::known`]): each list is
    /// placed as unsure of every time it names no minute for.
    pub(super) on: bool,
    /// The lists placed so, until they are placed as the store has them. Each stays pending ([`Pending`]) as long, so a
    /// start after this one copies it, whichever build it is of.
    pub(super) lists: std::collections::BTreeSet<String>,
}

impl Again {
    pub(super) fn new(store: Under<Bucket>, public: PathBuf, header: Vec<u8>) -> Again {
        let mut name = public.file_name().unwrap_or_default().to_owned();
        name.push(".pending");
        let pending = Arc::new(Pending::open(public.with_file_name(name)));
        Again {
            store,
            public,
            header,
            pending,
            copier: None,
            ours: None,
            unknown: Arc::default(),
        }
    }
    /// A served world's, before it listens: it asks `ours` ([`Again::still_ours`]), and the lists that are there say that
    /// it is not known yet what they lack ([`Unknown`]).
    pub(super) fn claimed(mut self, ours: directoryd::backup::May) -> Again {
        self.ours = Some(Arc::new(std::sync::Mutex::new(ours)));
        let lists = self.exported(|name| name == "index");
        self.pending.may_differ(&lists);
        self.unknown().on = true;
        for key in lists {
            // One that cannot be read or written stays as it is, and pending: the store's is copied.
            if let Ok(bytes) = std::fs::read(self.public_path(&key)) {
                let _ = self.place(&key, &bytes);
            }
        }
        self
    }
    pub(super) fn unknown(&self) -> std::sync::MutexGuard<'_, Unknown> {
        self.unknown.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// The store's lists say now what they lack: those in the export directory are placed as the store has them, the last
    /// day's first. One that is damaged there stays as it is, pending, until the run has written it over.
    pub(super) fn known(&self) -> Result<(), Refusal> {
        let lists: Vec<_> = {
            let mut unknown = self.unknown();
            unknown.on = false;
            unknown.lists.iter().rev().cloned().collect()
        };
        for key in lists {
            let (stored, write) = (self.get(&key)?, self.pending.newest(&key));
            match (stored, &self.copier) {
                (Some(o), _) => {
                    let _ = self.mirrored(&key, &o.bytes, write);
                }
                (None, copier) => {
                    self.unknown().lists.remove(&key);
                    if let Some(c) = copier {
                        c.hand(&key, write, None, &self.pending);
                    } else {
                        let removed = self.unplace(&key);
                        self.settled(&key, write, removed);
                    }
                }
            }
        }
        Ok(())
    }
    /// #8031: the public copies placed on a thread of their own ([`Copier`]), so the archiver's next store write never
    /// waits for the last one's copy (one concern, one thread: `docs/architecture/scaling.md`). Under a busy disk a
    /// copy's sync took up to 35 s, and the page's event index fell a minute behind the store's. A thread that cannot
    /// be started leaves each copy placed in its write, as before.
    pub(super) fn copying(mut self) -> Again {
        let copier = Arc::new(Copier::new(COPIES_MOST));
        let (placer, c) = (self.clone(), Arc::clone(&copier));
        let started = std::thread::Builder::new()
            .name("history-copies".into())
            .spawn(move || placer.copies(&c));
        if started.is_ok() {
            self.copier = Some(copier);
        }
        self
    }
    /// The copier's thread: each waiting key's newest bytes placed, first in order first, for as long as the world runs.
    pub(super) fn copies(&self, c: &Copier) {
        loop {
            if !self.place_first(c) {
                let w = c.lock();
                if w.order.is_empty() {
                    drop(c.ready.wait(w).unwrap_or_else(|e| e.into_inner()));
                }
            }
        }
    }
    /// The first waiting copy placed; false when none waits.
    pub(super) fn place_first(&self, c: &Copier) -> bool {
        let mut w = c.lock();
        let Some(key) = w.order.pop_front() else {
            return false;
        };
        let Some((write, copy)) = w.take(&key) else {
            return true;
        };
        w.say();
        drop(w);
        let placed = match &copy {
            Waiting::Bytes(bytes) => self.place(&key, bytes),
            Waiting::InStore => self.place_stored(&key),
            Waiting::Gone => self.unplace(&key),
        };
        let _w = c.lock();
        self.settled(&key, write, placed);
        true
    }
    /// `key`'s copy placed from the store's bytes, for one whose own were let go ([`COPIES_MOST`], #9795): they are its
    /// newest, checked as at a start. A store that does not answer is asked again, on this thread alone, until it does;
    /// a key the store no longer holds has its removal waiting behind this one.
    fn place_stored(&self, key: &str) -> Result<(), Refusal> {
        let object = loop {
            match self.store.get(key) {
                Err(e) if e.name == "store-unreachable" => std::thread::sleep(COPIES_ASK_AGAIN),
                answer => break answer?,
            }
        };
        let Some(object) = object else {
            return Ok(());
        };
        self.check(key, &object.bytes)?;
        self.place(key, &object.bytes)
    }
    /// The public copy of `key`: its bytes checked ([`Again::check`]), then placed ([`Again::place`]), either refusal
    /// returned (the tests' strict form of [`Again::mirrored`]).
    #[cfg(test)]
    pub(super) fn mirror(&self, key: &str, bytes: &[u8]) -> Result<(), Refusal> {
        if !history_public_key(key) {
            return Ok(());
        }
        self.check(key, bytes)?;
        self.place(key, bytes)
    }
    /// A public key's bytes are what they say they are. A refusal here is a corrupt archive, and ends the start.
    pub(super) fn check(&self, key: &str, bytes: &[u8]) -> Result<(), Refusal> {
        let fail = |detail: &str| Refusal {
            name: "history-export",
            detail: detail.into(),
        };
        let parts: Vec<_> = key.split('/').collect();
        match parts.as_slice() {
            ["header"] => {
                Header::read(bytes)?;
                if bytes != self.header {
                    return Err(fail("header differs"));
                }
            }
            ["bundles", day, "index"] => {
                let index = replica::history::DayIndex::read(bytes)?;
                if day.parse::<i64>() != Ok(index.day)
                    || index.bundles.iter().any(|(_, key, _)| {
                        !history_public_key(key)
                            || !key.starts_with("bundles/")
                            || key.ends_with("/index")
                    })
                {
                    return Err(fail("invalid public index"));
                }
            }
            ["bundles", day, name] => {
                let body = archive::bundle_body_named(bytes, digest_in(name))?;
                let bundle = replica::history::Bundle::read(&body)?;
                if bundle.header != Header::read(&self.header)?.hash().to_bytes()
                    || day.parse::<i64>() != Ok(replica::history::day_of(bundle.start))
                {
                    return Err(fail("bundle day differs"));
                }
                if digest_in(name).is_some_and(|digest| to_hex(&bundle.hash()) != digest) {
                    return Err(fail("bundle hash differs"));
                }
            }
            ["history", "everyone", "events", ..] => {
                replica::history::events::EventIndex::read(bytes)?;
            }
            ["history", "everyone", "counts", ..] => {
                replica::history::events::Counts::read(bytes)?;
            }
            ["history", "f", name] => {
                let named = replica::encode::from_hex(name).unwrap_or_default();
                if !replica::stream::far::is_named(&named, bytes) {
                    return Err(Refusal {
                        name: GROUND_DIFFERS,
                        detail: "ground file hash differs".into(),
                    });
                }
            }
            _ => return Err(fail("public key refused")),
        }
        Ok(())
    }
    /// Where the public copy of `key` sits in the export directory: at its key, except a day's event index once an
    /// hour of that day has an object of its own (V4, an hour of [`replica::history::events::SPLIT`] events or more).
    /// The day's key then names the directory of its hours, so its index sits in it as [`EVENTS_DAY_FILE`] (no hour's
    /// name), and the viewers' origin serves it at the day's URL (`v2/tools/origin/origin.mjs`).
    fn public_path(&self, key: &str) -> PathBuf {
        let path = self.public.join(key);
        if is_events_day(key) && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
            path.join(EVENTS_DAY_FILE)
        } else {
            path
        }
    }
    /// #10008: whether `key` is a day's index that names a minute the export directory does not have, in a start that has
    /// not copied the store's keys yet: the store had the minute, so it was not sent, and in a new folder it is not there.
    /// Such an index stays pending, and [`Again::restore_public`] places it after its minutes.
    fn ahead_of_its_minutes(&self, key: &str, bytes: &[u8]) -> bool {
        if !(key.starts_with("bundles/") && key.ends_with("/index")) {
            return false;
        }
        let waiting = match self.pending.lock() {
            s if s.restored => return false,
            s => s.failed.clone(),
        };
        replica::history::DayIndex::read(bytes).is_ok_and(|index| {
            let there = |k: &String| std::fs::symlink_metadata(self.public_path(k)).is_ok();
            let mut named = index.bundles.iter().map(|(_, k, _)| k);
            named.any(|k| !waiting.contains(k) && !there(k))
        })
    }
    /// #10267: the bundles that the export directory's own indexes name while a newer index is not placed there (a full
    /// disk). Its readers go by the older one, so what that names stays, in the store too.
    pub(super) fn named_behind(&self) -> std::collections::BTreeSet<String> {
        self.indexes_behind()
            .iter()
            .filter_map(|key| std::fs::read(self.public_path(key)).ok())
            .filter_map(|bytes| replica::history::DayIndex::read(&bytes).ok())
            .flat_map(|index| index.bundles.into_iter().map(|(_, key, _)| key))
            .collect()
    }
    /// The days' indexes whose newest copy is not placed.
    fn indexes_behind(&self) -> Vec<String> {
        let pending = self.pending.lock();
        let index = |k: &&String| k.starts_with("bundles/") && k.ends_with("/index");
        pending.failed.iter().filter(index).cloned().collect()
    }
    /// #10378: those indexes copied again, as the store has them. A running world writes the last day's again and again,
    /// a past day's only as an hour of it is thinned: not taken then (a full disk), it would name that hour's minutes
    /// until the next start, and they, and every hour after it, would stay. With its bytes, on the thread that writes
    /// them, so that it goes after the minutes it names ([`Copier::hand`]). A store that refuses is asked the next time.
    pub(super) fn indexes_again(&self) {
        for key in self.indexes_behind() {
            let waits = |c: &Arc<Copier>| c.lock().copy.contains_key(&key);
            if !self.copier.as_ref().is_some_and(waits)
                && let Ok(Some(object)) = self.store.get(&key)
                && !self.ahead_of_its_minutes(&key, &object.bytes)
            {
                let _ = self.mirrored(&key, &object.bytes, self.pending.newest(&key));
            }
        }
    }
    /// #8939: removes the copy of `key`, deleted from the store, from the export directory: none there is no refusal;
    /// a symlink or a directory is not followed or removed.
    pub(super) fn unplace(&self, key: &str) -> Result<(), Refusal> {
        let fail = |detail: &str| Refusal {
            name: "history-export",
            detail: detail.into(),
        };
        // The export directory, then each directory of the key, as [`Again::place`] walks them: none a symlink.
        let parts: Vec<_> = key.split('/').collect();
        let mut dir = self.public.clone();
        for at in 0..parts.len() {
            if at > 0 {
                dir.push(parts[at - 1]);
            }
            match std::fs::symlink_metadata(&dir) {
                Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
                Ok(_) => return Err(fail("directory symlink or type mismatch")),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(_) => return Err(fail("cannot inspect export directory")),
            }
        }
        let path = self.public_path(key);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && !m.file_type().is_symlink() => std::fs::remove_file(&path)
                .map_err(|_| Refusal {
                    name: "history-export",
                    detail: "cannot remove a deleted key's copy".into(),
                }),
            Ok(_) => Err(Refusal {
                name: "history-export",
                detail: "file symlink or type mismatch".into(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(Refusal {
                name: "history-export",
                detail: "cannot inspect export file".into(),
            }),
        }
    }
    /// #10378: the key of each copy of a large ground's file in the export directory, as [`Again::exported_bundles`].
    fn exported_grounds(&self) -> Vec<String> {
        let real_dir = |p: &std::path::Path| {
            std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
        };
        let under = self.public.join(archive::GROUNDS);
        if !real_dir(&self.public) || !real_dir(&self.public.join("history")) || !real_dir(&under) {
            return Vec::new();
        }
        let names = std::fs::read_dir(&under).into_iter().flatten().flatten();
        names
            .filter_map(|e| e.file_name().into_string().ok())
            .map(|name| format!("{}{name}", archive::GROUNDS))
            .collect()
    }
    /// #8939: the key of each bundle copy in the export directory (`bundles/<day>/<name>`, not the day indexes),
    /// following no symlink; none when it cannot be read.
    pub(super) fn exported_bundles(&self) -> Vec<String> {
        self.exported(|name| name != "index")
    }
    /// The key of each copy in the days' folders of the export directory whose name `takes` does.
    pub(super) fn exported(&self, takes: impl Fn(&str) -> bool) -> Vec<String> {
        let real_dir = |p: &std::path::Path| {
            std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
        };
        let names = |p: &std::path::Path| -> Vec<String> {
            std::fs::read_dir(p)
                .map(|d| {
                    d.flatten()
                        .filter_map(|e| e.file_name().into_string().ok())
                        .collect()
                })
                .unwrap_or_default()
        };
        let bundles = self.public.join("bundles");
        if !real_dir(&self.public) || !real_dir(&bundles) {
            return Vec::new();
        }
        let mut keys = Vec::new();
        for day in names(&bundles) {
            if !real_dir(&bundles.join(&day)) {
                continue;
            }
            for name in names(&bundles.join(&day)) {
                if takes(&name) {
                    keys.push(format!("bundles/{day}/{name}"));
                }
            }
        }
        keys
    }
    /// Writes the checked `bytes` of `key` into the export directory: no symlink followed, an immutable copy never
    /// changed. A refusal here is the mirror's alone; the store holds the key.
    pub(super) fn place(&self, key: &str, bytes: &[u8]) -> Result<(), Refusal> {
        let fail = |detail: &str| Refusal {
            name: "history-export",
            detail: detail.into(),
        };
        let parts: Vec<_> = key.split('/').collect();
        let mut path = self.public.clone();
        // The export directory itself, then each directory of the key.
        for at in 0..parts.len() {
            if at > 0 {
                path.push(parts[at - 1]);
            }
            match std::fs::symlink_metadata(&path) {
                Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
                // The first hour of a day split off after the day's index was placed: the index moves into the day's
                // directory, beside its hours.
                Ok(m)
                    if at > 0
                        && m.is_file()
                        && !m.file_type().is_symlink()
                        && is_events_day(&parts[..at].join("/")) =>
                {
                    let aside = path.with_extension("tmp");
                    std::fs::rename(&path, &aside)
                        .and_then(|()| std::fs::create_dir(&path))
                        .and_then(|()| std::fs::rename(&aside, path.join(EVENTS_DAY_FILE)))
                        .map_err(|_| fail("cannot move the day index beside its hours"))?;
                }
                Ok(_) => return Err(fail("directory symlink or type mismatch")),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => match own_folder(&path) {
                    Ok(true) => {}
                    Ok(false) => return Err(fail("directory symlink or type mismatch")),
                    Err(_) => return Err(fail("cannot create export directory")),
                },
                Err(_) => return Err(fail("cannot inspect export directory")),
            }
        }
        let path = self.public_path(key);
        if let Ok(metadata) = std::fs::symlink_metadata(&path) {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(fail("file symlink or type mismatch"));
            }
            if !history_mutable_key(key) {
                return if std::fs::read(&path)
                    .map_err(|_| fail("cannot inspect immutable export"))?
                    == bytes
                {
                    Ok(())
                } else {
                    Err(fail("immutable public bytes differ"))
                };
            }
        }
        if !is_days_list(key) {
            return view_out::write_whole(&path, bytes);
        }
        let mut unknown = self.unknown();
        if unknown.on {
            let mut list = replica::history::DayIndex::read(bytes)?;
            list.unsure_of_the_rest();
            view_out::write_unsynced(&path, &list.to_bytes()?)?;
            unknown.lists.insert(key.to_owned());
            return Ok(());
        }
        // Not synced either: a start copies all of them, and none waits here for a busy disk.
        if unknown.lists.contains(key) {
            view_out::write_unsynced(&path, bytes)?;
            unknown.lists.remove(key);
            return Ok(());
        }
        drop(unknown);
        view_out::write_whole(&path, bytes)
    }
    /// The store's public keys copied into the export directory at the start (#5485): the keys the last run left
    /// pending ([`Pending`]) and those the directory lacks, each read and checked; every key when the last run's list
    /// is not complete. A key already in the directory and not pending is not read: the start reads and writes what
    /// the last run left undone, not the whole public history. Called on the archiver's thread only: its read of the
    /// pending list, then its hand of each key on, is safe only where no other thread writes that list.
    pub(super) fn restore_public(&self) -> Result<(), Refusal> {
        let before = self.pending.before();
        let listed = self.store.list("")?;
        // #8939: a key the last run deleted from the store before its copy went.
        for key in before.iter().flatten() {
            if history_public_key(key) && listed.binary_search(key).is_err() {
                let removed = self.unplace(key);
                self.settled(key, self.pending.newest(key), removed);
            }
        }
        // With no complete list, the copy of any bundle, and of any file of a large ground (#10378), whose key the store no
        // longer holds.
        if before.is_none() {
            let copies = self.exported_bundles().into_iter();
            for key in copies.chain(self.exported_grounds()) {
                if history_public_key(&key) && listed.binary_search(&key).is_err() {
                    let removed = self.unplace(&key);
                    self.settled(&key, self.pending.newest(&key), removed);
                }
            }
        }
        // The files of large grounds first (#10197): a bundle names them.
        let (grounds, rest): (Vec<_>, Vec<_>) = listed
            .into_iter()
            .partition(|k| k.starts_with(archive::GROUNDS));
        for key in grounds.into_iter().chain(rest) {
            if !history_public_key(&key) {
                continue;
            }
            // #12168: it is there, and comes as the store has it once that says what it lacks ([`Again::known`]).
            if self.unknown().lists.contains(&key) {
                continue;
            }
            if let Some(pending) = &before
                && !pending.contains(&key)
                && std::fs::symlink_metadata(self.public_path(&key)).is_ok_and(|m| m.is_file())
            {
                continue;
            }
            // Gone since the list: the archiver that held the claim before was removing it (#10378). The index that does
            // not name it was written before.
            let Some(mut object) = self.store.get(&key)? else {
                continue;
            };
            // #10197: a ground's file that is damaged in the store is not placed and ends nothing either: a page that
            // looks for that square finds none until it is written again (#10378).
            if key.starts_with(archive::GROUNDS)
                && let Err(e) = self.check(&key, &object.bytes)
            {
                object = match self.ground_read_again(&key)? {
                    Ok(whole) => whole,
                    Err(now) => {
                        self.pending.failed(&key);
                        let _ = writeln!(
                            std::io::stderr(),
                            "worldd: the public history skips {key}, damaged in the store: {}; {now}",
                            e.detail
                        );
                        continue;
                    }
                };
            }
            match self.mirrored(&key, &object.bytes, self.pending.newest(&key)) {
                // #8923: a bundle of an older format (a fork's observed bundles of format 2, kept under their hash
                // keys) is not placed and ends nothing: its copy is skipped, with one line; the archive's remake, not
                // a start, removes it.
                Err(e) if e.name == "history-format" && key.starts_with("bundles/") => {
                    let _ = writeln!(
                        std::io::stderr(),
                        "worldd: the public history skips {key}, a bundle of an older format: {}",
                        e.detail
                    );
                }
                // A minute too large, as an older build stored it: skipped too. The archive's remake leaves it out, and
                // removes it once it is past that minute.
                Err(e) if e.name == archive::TOO_LARGE => {
                    let hashed = digest_in(&key).and_then(|_| key.rsplit_once('-'));
                    minute_left_out(hashed.map_or(&key, |(minute, _)| minute));
                }
                placed => placed?,
            }
        }
        self.pending.restored();
        Ok(())
    }
    /// #10378: the store gave the ground's file `key` damaged. It is read once more: whole now, it is the answer (the read
    /// was at fault). Damaged again, it is deleted from the store, if this world still holds its claim right before that,
    /// and the remake that follows writes it, as `archive::Shelf::take_files` asks the store what it has at its first
    /// file. A fork's open has asked, and made its bundles, before this: its next start writes it. A store that answers
    /// and does not delete it keeps it as it is, and the start goes on. Without a file, the words for what became of it.
    pub(super) fn ground_read_again(&self, key: &str) -> Result<Result<Object, String>, Refusal> {
        if let Some(again) = self.store.get(key)? {
            if self.check(key, &again.bytes).is_ok() {
                return Ok(Ok(again));
            }
            self.still_ours()?;
            match self.store.delete(key) {
                Ok(()) => {}
                Err(e) if e.name == "store-unreachable" => return Err(e),
                Err(e) => {
                    let why = refusal(e);
                    return Ok(Err(format!("it could not be removed there: {why}")));
                }
            }
        }
        Ok(Err("it is removed there, to be written again".into()))
    }
    /// [`Again::mirror`], whose placing ends nothing: the store holds the key, a public copy that cannot be placed is
    /// skipped, counted in `health.json` (`history_export`) and logged once per key. A local failure never stops the
    /// world. Bytes that fail their check are refused as before: a corrupt archive stops at the start.
    fn mirrored(&self, key: &str, bytes: &[u8], write: u64) -> Result<(), Refusal> {
        if !history_public_key(key) {
            return Ok(());
        }
        if let Err(e) = self.check(key, bytes) {
            self.pending.failed(key);
            return Err(e);
        }
        if key.starts_with("bundles/") && key.ends_with("/index") {
            self.grounds_again(key);
        }
        if let Some(c) = &self.copier {
            c.hand(key, write, Some(bytes), &self.pending);
            return Ok(());
        }
        let placed = self.place(key, bytes);
        self.settled(key, write, placed);
        Ok(())
    }
    /// #10197: the files of large grounds that the export directory did not take (a full disk), copied again before the
    /// day's index `mirrored` writes next, a few at a time. A bundle or an index is written again and so copied again; a
    /// ground's file is written once and named for good, and a page that looks back went without it until the next start.
    /// None while the thread has some of them left, or still the last `index`: they go before it ([`Copies::sorted_by`]),
    /// and with more each time a slow folder's index would stand still until the last file is there.
    pub(super) fn grounds_again(&self, index: &str) {
        let busy = |w: &Copies| w.in_store > 0 || w.copy.contains_key(index);
        if self.copier.as_ref().is_some_and(|c| busy(&c.lock())) {
            return;
        }
        for (key, write) in self.pending.grounds_again() {
            match &self.copier {
                Some(c) => c.hand_again(&key, write),
                None => {
                    let placed = self.place_stored(&key);
                    self.settled(&key, write, placed);
                }
            }
        }
    }
    /// `key`'s copy placed, or skipped: it stays pending, counted in `health.json` and logged once.
    pub(super) fn settled(&self, key: &str, write: u64, placed: Result<(), Refusal>) {
        if placed.is_ok() && !self.unknown().lists.contains(key) {
            self.pending.placed(key, write);
        } else {
            self.pending.failed(key);
        }
        if let Err(e) = placed {
            if key.starts_with(archive::GROUNDS) && e.name != GROUND_DIFFERS {
                self.pending.ground_failed(key);
            }
            let fault = refusal(e);
            if measures::HISTORY_EXPORT.fault(key, &fault) {
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: the public history skips {key}, the world goes on: {fault}"
                );
            }
        }
    }
}

/// The SHA-256, in hex, at the end of a bundle's key or name: none where it is stored under its start alone.
fn digest_in(name: &str) -> Option<&str> {
    let (_, digest) = name.rsplit_once('-')?;
    Some(digest).filter(|d| d.len() == 64)
}

/// The minutes the archive has left out of the public history since the last call, as too large, each said.
pub(super) fn say_left_out(a: &mut Archiver<Again>) {
    for start in a.left_out() {
        let day = replica::history::day_of(start);
        minute_left_out(&format!("bundles/{day:08}/{start:020}"));
    }
}

/// The public history goes on without `minute` (`bundles/<day>/<start>`), which is too large for it: counted in
/// `health.json` (`history_export`) and logged once.
fn minute_left_out(minute: &str) {
    if measures::HISTORY_EXPORT.fault(minute, archive::TOO_LARGE) {
        let _ = writeln!(
            std::io::stderr(),
            "worldd: the public history goes on without {minute}: more was changed in that minute than one may hold"
        );
    }
}

/// The most bytes of public copies that wait in memory for their thread (#9795). An open minute is written under its
/// content's hash, so each of its publishes, every few seconds, is a new key with a whole bundle: behind a folder that
/// does not keep up they grew without end. Now one waits for each window once the day's index is written, and past this
/// many bytes a waiting key keeps its place and not its bytes, which the thread reads from the store at its turn (a
/// day's index keeps them).
const COPIES_MOST: u64 = 64 << 20;

/// How long the copies' thread waits before it asks a store that did not answer again.
const COPIES_ASK_AGAIN: std::time::Duration = std::time::Duration::from_secs(5);

/// #8031: the public copies waiting for their thread ([`Again::copying`]): each key once, with its newest bytes, in
/// the order the keys were first handed; `history_copies` in `health.json` says how many, their bytes and how many
/// wait without them.
pub(super) struct Copier {
    pub(super) waiting: std::sync::Mutex<Copies>,
    pub(super) ready: std::sync::Condvar,
    /// The most bytes kept in memory ([`COPIES_MOST`]; a test's own).
    pub(super) most: u64,
}

/// What a waiting key's copy is to be.
pub(super) enum Waiting {
    /// These bytes.
    Bytes(Vec<u8>),
    /// The store's bytes, read when its turn comes: these would have passed [`COPIES_MOST`].
    InStore,
    /// None: the key was deleted from the store, and its copy goes (#8939).
    Gone,
}

#[derive(Default)]
pub(super) struct Copies {
    pub(super) order: std::collections::VecDeque<String>,
    pub(super) copy: std::collections::BTreeMap<String, (u64, Waiting)>,
    pub(super) held: u64,
    pub(super) in_store: u64,
}

impl Copies {
    /// `key`'s waiting copy, its counts with it; its place in the order is the caller's.
    pub(super) fn take(&mut self, key: &str) -> Option<(u64, Waiting)> {
        let taken = self.copy.remove(key);
        match &taken {
            Some((_, Waiting::Bytes(bytes))) => self.held -= bytes.len() as u64,
            Some((_, Waiting::InStore)) => self.in_store -= 1,
            Some((_, Waiting::Gone)) | None => {}
        }
        taken
    }
    /// The day's index `key`, waiting itself, sorts its day's waiting bundles (#9795). An open window's bundle is written
    /// under its content's hash (`bundles/<day>/<start>-<hash>`) at each publish, and the index names only the newest of
    /// a start: one is dropped, and returned, when the key named for its start waits too and was written no earlier;
    /// those the index names go before it. So the folder's index never names a bundle whose copy still waits. Any other
    /// bundle stays: a remake writes its bundles before the index that names them, and an index of the next day with no
    /// row, or of the same day with the old rows, may come between. The index keeps its place: at the end of a slow
    /// folder's queue each time, it might never be reached.
    fn sorted_by(&mut self, key: &str, index: &replica::history::DayIndex) -> Vec<(String, u64)> {
        let Some(day) = key.strip_suffix("index") else {
            return Vec::new();
        };
        let named: std::collections::BTreeSet<&str> =
            index.bundles.iter().map(|(_, k, _)| k.as_str()).collect();
        let newest: std::collections::BTreeMap<i64, &str> = index
            .bundles
            .iter()
            .map(|(start, k, _)| (*start, k.as_str()))
            .collect();
        let older = |k: &str, write: u64| {
            k.strip_prefix(day)
                .and_then(|name| name.rsplit_once('-'))
                .and_then(|(start, _)| start.parse::<i64>().ok())
                .and_then(|start| newest.get(&start))
                .filter(|named| **named != k)
                .and_then(|named| self.copy.get(*named))
                .is_some_and(|(at, copy)| *at >= write && !matches!(copy, Waiting::Gone))
        };
        let passed: std::collections::BTreeSet<String> = self
            .copy
            .range(day.to_owned()..)
            .take_while(|(k, _)| k.starts_with(day))
            .filter(|(k, (write, copy))| !matches!(copy, Waiting::Gone) && older(k, *write))
            .map(|(k, _)| k.clone())
            .collect();
        self.order.retain(|k| !passed.contains(k));
        if let Some(at) = self.order.iter().position(|k| k == key) {
            let after = self.order.split_off(at);
            // The files of large grounds, handed before the bundles that name them, stay before them (#10197).
            let (first, rest): (Vec<_>, Vec<_>) = after
                .into_iter()
                .partition(|k| named.contains(k.as_str()) || k.starts_with(archive::GROUNDS));
            self.order.extend(first);
            self.order.extend(rest);
        }
        passed
            .into_iter()
            .filter_map(|k| self.take(&k).map(|(write, _)| (k, write)))
            .collect()
    }
    pub(super) fn say(&self) {
        measures::HISTORY_COPIES.waiting(self.order.len() as u64, self.held, self.in_store);
    }
}

impl Copier {
    pub(super) fn new(most: u64) -> Copier {
        Copier {
            waiting: std::sync::Mutex::default(),
            ready: std::sync::Condvar::new(),
            most,
        }
    }
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Copies> {
        self.waiting.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// `key`'s copy of `bytes`, its write `write` ([`Pending::begin`]), handed to the thread; the key stays pending
    /// until the copy of its newest write is placed ([`Pending::placed`]). The store holds `bytes` already. A day's
    /// index sorts its day's waiting bundles ([`Copies::sorted_by`]); one it drops the store keeps, and a start copies it
    /// as any key the directory lacks. An index always waits with its bytes: the store's may be newer, and name a bundle
    /// not handed yet.
    pub(super) fn hand(&self, key: &str, write: u64, bytes: Option<&[u8]>, pending: &Pending) {
        let mut w = self.lock();
        pending.failed(key);
        if w.take(key).is_none() {
            w.order.push_back(key.to_owned());
        }
        let index = bytes
            .filter(|_| key.starts_with("bundles/") && key.ends_with("/index"))
            .and_then(|b| replica::history::DayIndex::read(b).ok());
        if let Some(index) = &index {
            for (old, write) in w.sorted_by(key, index) {
                pending.placed(&old, write);
            }
        }
        let copy = match bytes {
            None => Waiting::Gone,
            Some(b) if index.is_none() && w.held + b.len() as u64 > self.most => Waiting::InStore,
            Some(b) => Waiting::Bytes(b.to_vec()),
        };
        match &copy {
            Waiting::Bytes(b) => w.held += b.len() as u64,
            Waiting::InStore => w.in_store += 1,
            Waiting::Gone => {}
        }
        w.copy.insert(key.to_owned(), (write, copy));
        w.say();
        self.ready.notify_one();
    }
    /// `key`, whose copy failed and which waits no more, handed again: its bytes are read from the store at its turn.
    fn hand_again(&self, key: &str, write: u64) {
        let mut w = self.lock();
        if w.take(key).is_none() {
            w.order.push_back(key.to_owned());
        }
        w.in_store += 1;
        w.copy.insert(key.to_owned(), (write, Waiting::InStore));
        w.say();
        self.ready.notify_one();
    }
}

/// A day's event index in the export directory, once that day's key is the directory of its split hours.
const EVENTS_DAY_FILE: &str = "day";

/// Whether `key` is a day's object of the public event index (`history/everyone/events/<day>`).
fn is_events_day(key: &str) -> bool {
    key.strip_prefix("history/everyone/events/")
        .is_some_and(|day| !day.contains('/') && history_public_key(key))
}

std::thread_local! {
    /// The waits between a running archiver's tries of a call the store does not answer ([`persistently`]).
    static PERSIST: std::cell::Cell<Option<&'static [u64]>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with this thread's [`Again`] calls tried until the store takes them, after each of `waits` ms (the last
/// repeats): a running archiver's write is never given up on, so the archiver never stops on a store that is out of
/// reach or refuses ([`store_refused`]), and the parts that come meanwhile wait in its queue, in order. The archive's
/// open is not run so: it is tried whole ([`until_answered`], [`archiving`]).
pub(super) fn persistently<T>(waits: &'static [u64], f: impl FnOnce() -> T) -> T {
    /// Put back when `f` panics too (#9833): the archiver begins anew on the same thread.
    struct Back(Option<&'static [u64]>);
    impl Drop for Back {
        fn drop(&mut self) {
            PERSIST.with(|p| p.set(self.0));
        }
    }
    let _back = Back(PERSIST.with(|p| p.replace(Some(waits))));
    f()
}

/// Whether the store itself refused the call, so that the same call may be taken later (#9833): no answer, or any
/// answer that says nothing of what the store holds (a 403, a full disk, too many open files).
pub(super) fn store_refused(e: &Refusal) -> bool {
    matches!(e.name, "store-unreachable" | "store-error")
}

/// What an archiver's panic is called ([`archiving`]).
pub(super) const ARCHIVER_PANICKED: &str = "archiver-panicked";

/// The refusal of a write over a key that is written once and holds other bytes ([`Again::put`]).
const WRITTEN_OTHERWISE: &str = "archive-written-otherwise";

/// #9833: whether an archiver that ended on `e` begins anew after a pause ([`archiving`]): the store, the disk or a
/// panic ended it, or a write's condition failed, and none of these says that the history does not fit together. Any
/// other name, one nobody has thought of here too, says that the same bytes would be refused again (an object missing or
/// damaged, a hole, another world's archive, a record this build does not read) or that the archive is another
/// process's now (`claim-taken`): the archiver stays stopped, with that name in `health.json`.
pub(super) fn begins_anew(e: &Refusal) -> bool {
    store_refused(e)
        || matches!(
            e.name,
            // The log on the disk: not opened, not read, or cut further while it was read.
            "log-read" | "log-io"
            // The head, a day's manifest or an index is not the one this archiver last wrote. It asks for the world's
            // claim before it begins anew ([`Again::still_ours`]), so no other process writes them.
            | "precondition-failed"
            | ARCHIVER_PANICKED
        )
}

impl Again {
    /// #9833: whether this world still holds its claim, asked of the store before an archiver begins anew, before a
    /// refused call is tried again, and right before each write into the private archive or over a public file that holds
    /// something else ([`Again::put`]): once another process holds it (`claim-taken`) the archive is that one's to write,
    /// and this archiver ends for good. A store that does not say is `store-unreachable`, so nothing is written then
    /// either, and the call is tried again.
    pub(super) fn still_ours(&self) -> Result<(), Refusal> {
        let Some(ours) = &self.ours else {
            return Ok(());
        };
        let ours = ours.lock().unwrap_or_else(|e| e.into_inner());
        ours().map_err(|e| match e.name {
            worldd::backup_claim::TAKEN => e,
            _ => Refusal {
                name: "store-unreachable",
                detail: e.detail,
            },
        })
    }

    /// `call`, tried again while the store refuses it ([`store_refused`]) when this thread runs [`persistently`] (else
    /// once): `archive` in `health.json` says `behind` with the fault and the next try meanwhile, and what it said
    /// before (`current`) once the store took it.
    pub(super) fn answered<T>(
        &self,
        mut call: impl FnMut() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        #[cfg(test)]
        staged_panic(&self.public);
        let Some(waits) = PERSIST.with(std::cell::Cell::get) else {
            return call();
        };
        let mut tries = 0u64;
        let mut before = String::new();
        loop {
            // The store may have refused for hours: another process may hold the claim by now.
            let ours = if tries == 0 {
                Ok(())
            } else {
                self.still_ours()
            };
            match ours.and_then(|()| call()) {
                Err(e) if store_refused(&e) && !waits.is_empty() => {
                    tries += 1;
                    // A rate-limited store's `Retry-After`, when longer, bounded (R18).
                    let after = directoryd::directory::store::retry_after(&e)
                        .map_or(0, |d| d.as_millis() as u64);
                    let wait = waits[(tries as usize - 1).min(waits.len() - 1)].max(after);
                    let fault = refusal(e);
                    if tries == 1 {
                        before = measures::ARCHIVE.said();
                        measures::ARCHIVE_FAULTS.count(&fault);
                    }
                    measures::ARCHIVE.behind(&fault, tries, wait);
                    let _ = writeln!(
                        std::io::stderr(),
                        "worldd: the archive is behind, the world goes on: {fault}; try {tries} unanswered, the next in {wait} ms"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(wait));
                }
                answer => {
                    #[cfg(test)]
                    staged_panic(&self.public);
                    if tries > 0 && answer.is_ok() {
                        measures::ARCHIVE.set_json(std::mem::take(&mut before));
                        let _ = writeln!(
                            std::io::stderr(),
                            "worldd: the archive caught up: the store answered after {tries} unanswered tries"
                        );
                    }
                    return answer;
                }
            }
        }
    }
}

impl Store for Again {
    fn get(&self, key: &str) -> Result<Option<Object>, Refusal> {
        self.answered(|| self.store.get(key))
    }
    fn list(&self, prefix: &str) -> Result<Vec<String>, Refusal> {
        self.answered(|| self.store.list(prefix))
    }
    fn listed(&self, prefix: &str) -> Result<Vec<(String, Tag)>, Refusal> {
        self.answered(|| self.store.listed(prefix))
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> Result<String, Refusal> {
        // Listed as pending before the store holds it, until its copy is placed (#5485).
        let write = if history_public_key(key) {
            self.pending.begin(key)
        } else {
            0
        };
        #[cfg(test)]
        if key.starts_with("bundles/") && key.ends_with("/index") {
            let index = replica::history::DayIndex::read(bytes)?;
            let last = index.bundles.iter().map(|b| b.0).max().unwrap_or(-1);
            let wrote = (self.public.clone(), key.to_owned(), last);
            INDEXES.lock().unwrap().push(wrote);
        }
        // A try the store did not answer may have been done: a later try refused on its condition is then read back,
        // and these bytes there are this write's.
        let mut unanswered = false;
        let result = self
            .answered(|| {
                // The private archive's keys do not say which process wrote them, and what is closed there stays. Nor does
                // the mark of how far the history is thinned (#10378).
                if key.starts_with("archive/") || key == archive::thin::KEPT {
                    self.still_ours()?;
                }
                let tried = match self.store.put(key, bytes, when) {
                    Err(e)
                        if e.name == "precondition-failed"
                            && (when == When::Absent || unanswered) =>
                    {
                        match self.store.get(key)? {
                            Some(old) if old.bytes == bytes => Ok(old.etag),
                            Some(old) if when == When::Absent && history_mutable_key(key) => {
                                self.still_ours()?;
                                self.store.put(key, bytes, When::Is(&old.etag))
                            }
                            Some(_) if when == When::Absent => Err(Refusal {
                                name: WRITTEN_OTHERWISE,
                                detail: format!("{key}: written once, and it holds other bytes"),
                            }),
                            _ => Err(e),
                        }
                    }
                    other => other,
                };
                if tried.as_ref().is_err_and(store_refused) {
                    unanswered = true;
                }
                tried
            })
            .inspect_err(|_| {
                if history_public_key(key) {
                    self.pending.failed(key);
                }
            })?;
        #[cfg(test)]
        if KILLED_AFTER_STORE.get() {
            return Err(Refusal {
                name: "killed",
                detail: "staged kill after the store write (test)".into(),
            });
        }
        if !self.ahead_of_its_minutes(key, bytes) {
            self.mirrored(key, bytes, write)?;
        }
        Ok(result)
    }
    /// #8939: a public key deleted from the store (a bundle a remake no longer has) is taken from the export directory
    /// too, listed as pending as a write is until its copy is gone.
    fn delete(&self, key: &str) -> Result<(), Refusal> {
        let public = history_public_key(key);
        let write = if public { self.pending.begin(key) } else { 0 };
        self.answered(|| self.store.delete(key)).inspect_err(|_| {
            if public {
                self.pending.failed(key);
            }
        })?;
        if !public {
            return Ok(());
        }
        if let Some(c) = &self.copier {
            c.hand(key, write, None, &self.pending);
            return Ok(());
        }
        let removed = self.unplace(key);
        self.settled(key, write, removed);
        Ok(())
    }
}
