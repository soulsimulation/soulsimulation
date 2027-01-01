//! The latest minutes of the public history while a start makes the rest again (#12168).
//!
//! A start makes the history again from the world's first record, oldest minute first, so what a viewer asks for most,
//! a minute ago, came last: half an hour after the start for a world with weeks of past, and later the older it got.
//! [`Edge`] is a second [`Bundler`] that goes on from a checkpoint instead: the world's whole state near the end of its
//! log. It passes over the minute that it begins in, and each minute from the next one on is the one that the remake comes to
//! (the same records on the same state), stored under the same key, so the remake finds it there and sends nothing (#10008).
//! It runs on a thread of its own, which reads the log and holds the second state until the remake is through
//! ([`Archiver::follow`]); the archiver's thread alone writes ([`Shelf::put_live`]).
//!
//! What is stored never lacks a minute between two that are there: a run that is killed leaves no word of what it lacked, and
//! the next one, of any build, would tell of the minute before as if the world had stood still. So an edge is followed only
//! from a minute on that the store has ([`Found::newest`]), and its minutes are stored and named oldest first. Then each is as
//! good as one that the last run left, and stays when the edge ends.
//!
//! A day's index says itself how far it is sure ([`Shelf::unsure_of`]): up to the time before which everything is stored
//! ([`Shelf::told`]), and of nothing after. That stays true whatever becomes of the edge, the archiver or the process, so
//! nobody has to take it back, and a viewer who asks for a later moment is told that it is not there yet.

use super::*;
use std::sync::mpsc::TryRecvError;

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
    /// From this time on the edge has made every minute there is, up to `to`.
    from: i64,
    to: i64,
    /// The files of large grounds that came to hand until now. They wait for a minute, which may name them.
    files: Vec<File>,
    /// In their order, the open one last.
    made: Vec<Minute>,
}

/// What an archiver that starts says to whoever makes its [`Edge`].
#[derive(Clone, Copy, Debug)]
pub struct Found {
    /// Where the newest minute starts that the store had and a day's index names: up to it nothing is lacking, and it may
    /// itself be half made. An edge has to make this one again, or its minutes are not taken ([`Edge::first_whole`]).
    pub newest: i64,
    /// The hash of a based archive's base.
    pub base: Option<[u8; 32]>,
}

/// Starts an edge for a based archive that opens, which makes its history again before it is open: the days' indexes in
/// its store say now what they may not tell of.
pub type Starts<'a, S> = &'a dyn Fn(&S, Found) -> R<Option<Receiver<Minutes>>>;

/// The edge that an archiver follows. Its end is the channel's: what it made by then stays.
#[derive(Default)]
pub(super) struct Following {
    said: Option<Receiver<Minutes>>,
    /// Its minutes were found to join what the store has.
    joins: bool,
}

/// Makes the minutes from a checkpoint on.
pub struct Edge {
    bundler: Bundler,
    header: Header,
    from: Option<i64>,
    /// The latest time of the parts fed.
    reached: i64,
    /// A based archive's: where a minute of it starts, and so each of them.
    anchor: Option<i64>,
    made: Vec<Minute>,
    files: Vec<File>,
    /// A record came since the open minute was last given.
    fresh: bool,
}

impl Edge {
    /// An edge that goes on from `state`, a checkpoint's, in an archive that is not based; `closed` and `kept` as the
    /// archiver has them ([`Archiver::keeping_fields`]). It holds the state twice, as any [`Bundler`].
    pub fn new(
        state: State,
        header: &Header,
        closed: ClosedKinds,
        kept: Option<KeptFields>,
    ) -> Edge {
        let mut bundler = Bundler::new(state.root, state.nodes[&state.root].kind.clone());
        (bundler.before, bundler.after) = (state.clone(), state);
        Edge {
            bundler: bundler.keeping_fields(closed, kept),
            header: header.clone(),
            from: None,
            reached: i64::MIN,
            anchor: None,
            made: Vec::new(),
            files: Vec::new(),
            fresh: false,
        }
    }

    /// [`Edge::new`] in a based archive, which goes by `redactions`: what its open says of it is `of`.
    pub fn based(
        state: State,
        header: &Header,
        (closed, kept): (ClosedKinds, Option<KeptFields>),
        redactions: Redactions,
        of: &Found,
    ) -> Edge {
        let mut edge = Edge::new(state, header, closed, kept);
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
        if let Some(at) = record_at(bytes)? {
            let first = || Edge::first_whole(at, self.anchor);
            self.from = self.from.or_else(|| Some(first()));
            self.reached = self.reached.max(at);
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
        let (Some(from), Some(last)) = (self.from, self.made.last()) else {
            return Ok(Minutes::default());
        };
        // With a part after it that was not asked for, the last one made is whole.
        let to = match self.fresh {
            true => last.start.saturating_add(WINDOW),
            false => self.reached,
        };
        Ok(Minutes {
            from,
            to,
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
                Ok(m) if m.made.is_empty() => {}
                Ok(m) => {
                    self.joins = self.joins || shelf.joins(&m)?;
                    match self.joins {
                        true => shelf.put_live(m)?,
                        false => self.said = None,
                    }
                }
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => self.said = None,
            }
        }
        Ok(())
    }
}

impl<S: Store> Archiver<S> {
    /// What the store had as this run opened, while the run makes it again; none when there is nothing to make again
    /// ([`Archiver::catching_up`]), or when an edge is followed already.
    pub fn found(&self) -> R<Option<Found>> {
        if !self.shelf.catching || self.following.said.is_some() {
            return Ok(None);
        }
        let newest = self.shelf.newest_named()?;
        Ok(newest.map(|newest| Found { newest, base: None }))
    }

    /// An open that makes its history again follows an edge from there on ([`Starts`]).
    pub(super) fn starts(&mut self, starts: Starts<'_, S>) -> R<()> {
        self.shelf.catching_up()?;
        let base = self.based.as_ref().map(|(_, base)| base.bytes());
        let base = base.transpose()?.map(|b| sha256(&b));
        if let Some(Found { newest, .. }) = self.found()?
            && let Some(said) = starts(&self.shelf.store, Found { newest, base })?
        {
            self.follow(said);
        }
        Ok(())
    }

    /// From here until it has caught up the archiver names what an edge has `said` that it made, too.
    pub fn follow(&mut self, said: Receiver<Minutes>) {
        self.following = Following {
            said: Some(said).filter(|_| self.shelf.catching),
            joins: false,
        };
    }
}

impl<S: Store> Shelf<S> {
    /// Where the newest minute starts that the store has and a day's index names.
    pub(super) fn newest_named(&self) -> R<Option<i64>> {
        let days: BTreeSet<i64> = self.stale.values().map(|f| day_of(f.start)).collect();
        for day in days.into_iter().rev() {
            let stored = self.store.get(&self.index_key(day))?;
            // The run writes one that cannot be read over: it names nothing.
            let ix = stored.and_then(|o| DayIndex::read(&o.bytes).ok());
            let rows = ix.into_iter().flat_map(|ix| ix.bundles);
            let there = rows.filter(|(_, key, _)| self.stale.contains_key(key));
            if let Some(newest) = there.map(|(start, _, _)| start).max() {
                return Ok(Some(newest));
            }
        }
        Ok(None)
    }

    /// Whether nothing can lie between the newest minute of the store and the first that an edge made.
    fn joins(&self, m: &Minutes) -> R<bool> {
        Ok(self.newest_named()?.is_some_and(|newest| m.from <= newest))
    }

    /// Stores the minutes an edge has made and names them in their days' indexes. Each counts as one that the run found: it
    /// stays until the run has made it again, or has passed it and not made it ([`Shelf::drop_stale`]).
    fn put_live(&mut self, m: Minutes) -> R<()> {
        self.store_files(m.files)?;
        let mut days: BTreeMap<i64, Vec<Minute>> = BTreeMap::new();
        for b in m.made {
            days.entry(day_of(b.start)).or_default().push(b);
        }
        // A day is named before anything of the next one is stored: stopped between the two, the store still says by its
        // newest day what it lacks.
        while let Some((day, made)) = days.pop_first() {
            let mut rows = Vec::new();
            for b in made {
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
                }
                let md5 = directoryd::directory::store::md5(&b.stored);
                let tag = Tag(Some((b.stored.len() as u64, md5)));
                let start = b.start;
                self.stale.insert(key.clone(), super::Found { start, tag });
                rows.push(Shelved {
                    start,
                    key,
                    hash: b.hash,
                });
            }
            // Everything before the next one that is not stored is there now.
            let next = days.values().flatten().map(|b| b.start).next();
            self.told = self.told.max(Some(next.unwrap_or(m.to)));
            // The run may have made the day's last minutes itself and not named them yet.
            let runs = self.day.as_ref().is_some_and(|(ix, _)| ix.day == day);
            if !rows.is_empty() || runs {
                self.last_named = self.last_named.max(rows.last().map(|row| row.start));
                self.name_live(day, rows)?;
            }
        }
        Ok(())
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
}
