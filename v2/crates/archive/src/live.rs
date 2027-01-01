//! The latest minutes of the public history while a start makes the rest again (#12168).
//!
//! A start makes the history again from the world's first record, oldest minute first, so what a viewer asks for most,
//! a minute ago, came last: half an hour after the start for a world with weeks of past, and later the older it got.
//! [`Edge`] is a second [`Bundler`] that goes on from a checkpoint instead: the world's whole state near the end of its
//! log. It passes over the minute that it begins in, and each minute from the next one on is the one that the remake comes to
//! (the same records on the same state), stored under the same key, so the remake finds it there and sends nothing (#10008).
//! It runs on a thread of its own, which reads the log and holds the second state until the remake is through
//! ([`Archiver::follow`]); the archiver's thread alone writes ([`Shelf::put_live`]).

use super::*;

/// A minute as it goes to the store, made on the edge's thread.
struct Minute {
    start: i64,
    hash: [u8; 32],
    stored: Vec<u8>,
    /// Stored under its content's hash: the open minute, and every one of a based archive.
    hashed: bool,
}

/// What an [`Edge`] has made since it was last asked.
#[derive(Default)]
pub struct Minutes {
    /// From this time on the edge has made every minute there is.
    from: i64,
    files: Vec<File>,
    /// In their order, the open one last.
    made: Vec<Minute>,
}

/// What the edge's thread tells the archiver's.
pub enum Said {
    /// Minutes made, the first of them only once the edge has read all that the log held then. None is a sign of life.
    Minutes(Minutes),
    /// It ended: what it made is not followed any more, and is not to be counted on.
    Ended(Refusal),
}

/// What an archiver that starts says to whoever makes its [`Edge`].
#[derive(Clone, Copy, Debug)]
pub struct Found {
    /// Where the newest minute starts that the store had.
    pub newest: i64,
    /// The hash of a based archive's base.
    pub base: Option<[u8; 32]>,
}

/// Starts an edge for a based archive that opens, which makes its history again before it is open: the days' indexes in
/// its store say now what they may not tell of.
pub type Starts<'a, S> = &'a dyn Fn(&S, Found) -> R<Option<Receiver<Said>>>;

/// What an archiver follows, and the minutes of it that the days' indexes name.
#[derive(Default)]
pub(super) struct Following {
    said: Option<Receiver<Said>>,
}

/// The minutes of an edge in a [`Shelf`].
pub(super) struct Live {
    pub(super) from: i64,
    /// Those that only the edge has stored, each with its start.
    keys: BTreeMap<String, i64>,
}

/// Makes the minutes from a checkpoint on.
pub struct Edge {
    bundler: Bundler,
    header: Header,
    from: Option<i64>,
    /// A based archive's: where a minute of it starts, and so each of them.
    anchor: Option<i64>,
    made: Vec<Minute>,
    files: Vec<File>,
    /// A record came since the open minute was last given.
    fresh: bool,
}

impl Edge {
    /// An edge that goes on from `tree`, a checkpoint's, in an archive that is not based; `closed` and `kept` as the
    /// archiver has them ([`Archiver::keeping_fields`]).
    pub fn new(
        tree: &Tree,
        header: &Header,
        closed: ClosedKinds,
        kept: Option<KeptFields>,
    ) -> Edge {
        let state = tree.to_state();
        let mut bundler = Bundler::new(state.root, state.nodes[&state.root].kind.clone());
        (bundler.before, bundler.after) = (state.clone(), state);
        Edge {
            bundler: bundler.keeping_fields(closed, kept),
            header: header.clone(),
            from: None,
            anchor: None,
            made: Vec::new(),
            files: Vec::new(),
            fresh: false,
        }
    }

    /// [`Edge::new`] in a based archive, which goes by `redactions`: what its open says of it is `of`.
    pub fn based(
        tree: &Tree,
        header: &Header,
        (closed, kept): (ClosedKinds, Option<KeptFields>),
        redactions: Redactions,
        of: &Found,
    ) -> Edge {
        let mut edge = Edge::new(tree, header, closed, kept);
        edge.bundler.header = Some(header.clone());
        edge.bundler.redactions = redactions;
        edge.bundler.based = Some(BasedHistory {
            anchor: Some(of.newest),
            open: None,
            base_hash: of.base.unwrap_or_default(),
        });
        edge.anchor = Some(of.newest);
        edge
    }

    /// Where its first whole minute starts, when the first part after the checkpoint is one of time `at` and one of the
    /// archive's minutes starts at `anchor`.
    pub fn first_whole(at: i64, anchor: Option<i64>) -> i64 {
        let anchor = anchor.unwrap_or(0);
        ((at - anchor).div_euclid(WINDOW) + 1) * WINDOW + anchor
    }

    /// Feeds the next part of the log, its record `n`.
    pub fn feed(&mut self, n: u64, bytes: &[u8]) -> R<()> {
        if self.from.is_none() {
            let at = record_at(bytes)?;
            self.from = at.map(|at| Edge::first_whole(at, self.anchor));
        }
        let done = match self.bundler.based {
            Some(_) => self.bundler.feed_based(&self.header, n, bytes)?,
            None => self.bundler.feed(&self.header, bytes)?,
        };
        self.takes(done, false);
        self.fresh = true;
        Ok(())
    }

    fn takes(&mut self, bundles: Vec<Bundle>, open: bool) {
        self.files.extend(self.bundler.files().0);
        for b in bundles {
            if self.from.is_some_and(|from| b.start >= from) {
                self.made.push(Minute {
                    start: b.start,
                    hash: b.hash(),
                    stored: bundle_stored(&b),
                    hashed: open || b.observation.is_some(),
                });
            }
        }
    }

    /// What it made since the last call, with the open minute as it stands when `open` and a part came since.
    pub fn take(&mut self, open: bool) -> R<Minutes> {
        if open && std::mem::take(&mut self.fresh) {
            let bundle = self.bundler.open_bundle()?;
            self.takes(bundle.into_iter().collect(), true);
        }
        Ok(Minutes {
            from: self.from.unwrap_or(i64::MAX),
            files: std::mem::take(&mut self.files),
            made: std::mem::take(&mut self.made),
        })
    }

    /// The bytes that wait for [`Edge::take`].
    pub fn waiting(&self) -> usize {
        self.made.iter().map(|m| m.stored.len()).sum()
    }
}

impl Following {
    /// Takes what the edge said since the last call, if one is followed.
    pub(super) fn take<S: Store>(&mut self, shelf: &mut Shelf<S>) -> R<()> {
        while let Some(said) = &self.said {
            match said.try_recv() {
                Ok(Said::Minutes(m)) => shelf.put_live(m)?,
                Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(()),
                // A thread that panicked says nothing more.
                Ok(Said::Ended(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.said = None;
                    shelf.drop_live()?;
                }
            }
        }
        Ok(())
    }
}

impl<S: Store> Archiver<S> {
    /// What the store had as this run opened, while the run makes it again; none when there is nothing to make again
    /// ([`Archiver::catching_up`]), or when an edge is followed already.
    pub fn found(&self) -> Option<Found> {
        let newest = self.shelf.newest_found;
        let newest = newest.filter(|_| self.shelf.catching && self.following.said.is_none())?;
        Some(Found { newest, base: None })
    }

    /// An open that makes its history again follows an edge from there on ([`Starts`]).
    pub(super) fn starts(&mut self, starts: Starts<'_, S>) -> R<()> {
        self.shelf.catching_up()?;
        let base = self.based.as_ref().map(|(_, base)| base.bytes());
        let base = base.transpose()?.map(|b| sha256(&b));
        if let Some(Found { newest, .. }) = self.found()
            && let Some(said) = starts(&self.shelf.store, Found { newest, base })?
        {
            self.follow(said);
        }
        Ok(())
    }

    /// Follows no edge any more, and lets go of what it made.
    pub(super) fn unfollow(&mut self) -> R<()> {
        self.following = Following::default();
        self.shelf.drop_live()
    }

    /// From here until it has caught up the archiver names what an edge `said` to have made, too.
    pub fn follow(&mut self, said: Receiver<Said>) {
        self.following.said = Some(said).filter(|_| self.shelf.catching);
    }
}

impl<S: Store> Shelf<S> {
    /// Stores the minutes an edge has made and names them in their days' indexes. Each counts as one that the run found: it
    /// stays until the run has made it again, or has passed it and not made it ([`Shelf::drop_stale`]).
    fn put_live(&mut self, m: Minutes) -> R<()> {
        if !self.catching || m.made.is_empty() {
            return Ok(());
        }
        self.store_files(m.files)?;
        let mut days: BTreeMap<i64, Vec<Shelved>> = BTreeMap::new();
        let mut keys = Vec::new();
        for b in m.made {
            let run_has = self
                .reached
                .is_some_and(|r| b.start.saturating_add(WINDOW) <= r);
            if run_has || self.thins(b.start) {
                continue;
            }
            let key = self.key_of(b.start, &b.hash, b.hashed);
            if !self.stale.get(&key).is_some_and(|f| f.tag.is(&b.stored)) {
                if b.hashed {
                    immutable_store(&self.store, &key, &b.stored)?;
                } else {
                    put(&self.store, &key, &b.stored, None)?;
                }
                self.writes.bundles += 1;
                keys.push((key.clone(), b.start));
            }
            let md5 = directoryd::directory::store::md5(&b.stored);
            let tag = Tag(Some((b.stored.len() as u64, md5)));
            let start = b.start;
            self.stale.insert(key.clone(), super::Found { start, tag });
            days.entry(day_of(start)).or_default().push(Shelved {
                start,
                key,
                hash: b.hash,
            });
        }
        let first = self.live.is_none();
        let live = self.live.get_or_insert_with(|| Live {
            from: m.from,
            keys: BTreeMap::new(),
        });
        live.keys.extend(keys);
        let named: BTreeSet<i64> = days.keys().copied().collect();
        for (day, rows) in days {
            self.name_live(day, rows)?;
        }
        // The day the last run ended in may have none of them, and knows now up to where it may not tell.
        match self.newest_found.map(day_of) {
            Some(day) if first && !named.contains(&day) => self.say_unsure(day),
            _ => Ok(()),
        }
    }

    /// Names `rows` in the index of `day`, which another day's remake may leave closed meanwhile.
    fn name_live(&mut self, day: i64, rows: Vec<Shelved>) -> R<()> {
        if self.day.as_ref().is_some_and(|(ix, _)| ix.day == day) {
            for row in rows {
                self.index_row(row)?;
            }
            return self.write_index();
        }
        let key = self.index_key(day);
        let stored = self.store.get(&key)?;
        let etag = stored.as_ref().map(|o| o.etag.clone());
        // One that cannot be read is written over, as the remake does.
        let mut ix = stored
            .and_then(|o| DayIndex::read(&o.bytes).ok())
            .unwrap_or_default();
        ix.day = day;
        let mut passed = Vec::new();
        for row in rows {
            let old = ix
                .bundles
                .iter()
                .filter(|(s, k, _)| *s == row.start && *k != row.key);
            passed.extend(old.map(|(_, k, _)| k.clone()));
            ix.bundles.retain(|(s, _, _)| *s != row.start);
            self.older.remove(&row.key);
            passed.retain(|k| *k != row.key);
            ix.bundles.push((row.start, row.key, row.hash));
        }
        ix.bundles.sort_by_key(|(start, _, _)| *start);
        ix.unsure = self.unsure_of(&ix);
        self.notes_unsure(day, &ix.unsure);
        put(&self.store, &key, &ix.to_bytes()?, etag.as_deref())?;
        self.writes.indexes += 1;
        // The older copies of an open minute go a while after the index has let them go ([`Shelf::let_go`]).
        let passed = passed.into_iter().filter(|k| hashed_start(k).is_some());
        self.older.extend(passed.map(|k| (k, Older::Unnamed)));
        Ok(())
    }

    /// Stores the files of large grounds that the store does not have. Which of them the history needs, the remake says.
    fn store_files(&mut self, files: Vec<File>) -> R<()> {
        if files.is_empty() {
            return Ok(());
        }
        let under = format!("{}{GROUNDS}", self.prefix);
        let mut there = match self.grounds.take() {
            Some(there) => there,
            None => self.store.list(&under)?.into_iter().collect(),
        };
        for (hash, file) in files {
            let key = format!("{under}{}", replica::encode::to_hex(&hash.to_bytes()));
            if !there.contains(&key) {
                immutable_store(&self.store, &key, &file)?;
                there.insert(key);
            }
        }
        self.grounds = Some(there);
        Ok(())
    }

    /// Lets go of every minute that only the edge made: out of the indexes, which are unsure again of all after what the last
    /// run left, and out of the store.
    pub(super) fn drop_live(&mut self) -> R<()> {
        let Some(live) = self.live.take() else {
            return Ok(());
        };
        let mut days: BTreeMap<i64, BTreeSet<String>> = BTreeMap::new();
        for (key, start) in live.keys {
            if self.stale.remove(&key).is_some() {
                days.entry(day_of(start)).or_default().insert(key);
            }
        }
        for (day, keys) in days {
            self.unname(day, &keys)?;
            self.say_unsure(day)?;
            for key in keys {
                self.older.remove(&key);
                match self.store.delete(&key) {
                    Err(e) if e.name != "store-cannot-delete" => return Err(e),
                    _ => {}
                }
            }
        }
        self.newest_found
            .map_or(Ok(()), |at| self.say_unsure(day_of(at)))
    }
}
