//! The hours of a world's saved history that are thinned (#10378). The history kept every minute in which something
//! happened, and the files of large grounds with it, for good. A world given a limit ([`Shelf::thin`]) keeps every
//! minute until they weigh more than it, then the first minute of each hour, from the oldest hour on; the last whole
//! hour is never thinned. A minute stands alone: it holds the whole public state at its start, and names every file of
//! a large ground it needs, so a file goes only when no kept minute needs it.
//!
//! What is gone is said in the store by one private object, the mark ([`KEPT`]): before that world time only the first
//! minute of each hour is kept. It is written before anything goes, and every start, which makes the whole history
//! again from the log, goes by it. So an end anywhere is finished by the next start, and nothing thinned comes back. The
//! private archive and the event index hold everything still: without the mark a start makes every minute again.

use super::*;
use replica::ids::Hash;

/// The mark: `{1: format, 2: world time}`, in the store beside the public history it speaks of. Not in the private archive,
/// which may be made again whole, and in no folder: a world restored into an empty one goes by it too.
pub const KEPT: &str = "history/kept";

/// The least a file weighs, whatever its length: a disk ends by its many small files too.
pub const LEAST_WEIGHT: u64 = 16 << 10;

/// What a world's saved history keeps, and weighs: its minutes and the files of large grounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weight {
    pub minutes: u64,
    pub files: u64,
    pub bytes: u64,
    /// Before this world time only the first minute of each hour is kept.
    pub thinned: Option<i64>,
    /// It weighs more than it may, and every hour that may be thinned is.
    pub over: bool,
}

/// A file of a large ground: from the first minute that named it to the last time one did, none while the ground names
/// it still. Between them it counts as named throughout.
struct GroundFile {
    size: u64,
    from: i64,
    to: Option<i64>,
}

/// What a run knows of the minutes it has made, which are all there are once it has caught up.
pub(super) struct Kept {
    /// The mark; `i64::MIN` for none.
    whole: i64,
    /// Each minute kept, by its start, and its stored length.
    minutes: BTreeMap<i64, u64>,
    /// By day, the end of the last hour that a minute is gone from: what the day's index says ([`DayIndex::thinned`]).
    thinned: BTreeMap<i64, i64>,
    /// The files of large grounds that the minutes made so far name, by key, and the keys of those named now.
    files: BTreeMap<String, GroundFile>,
    now: BTreeSet<String>,
    /// Those of them not in the store: they wait for a minute that is kept.
    held: BTreeMap<String, Vec<u8>>,
    /// Bundles that leave their day's index with its next write.
    leaving: BTreeSet<String>,
    /// Whether a minute went since the files were last looked over.
    unswept: bool,
    /// Whether this run was fed the history from its first part: else it knows too little to thin any.
    pub(super) all: bool,
}

fn hour_of(at: i64) -> i64 {
    at.div_euclid(HOUR) * HOUR
}

fn mark_of(bytes: &[u8]) -> Option<i64> {
    let Value::Map(m) = dec(bytes).ok()? else {
        return None;
    };
    match (m.get(&1)?, m.get(&2)?) {
        (Value::Uint(1), Value::Uint(n)) => i64::try_from(*n).ok(),
        (Value::Uint(1), Value::Nint(n)) => Some(-1 - i64::try_from(*n).ok()?),
        _ => None,
    }
}

impl Kept {
    pub(super) fn new(whole: i64) -> Kept {
        Kept {
            whole,
            minutes: BTreeMap::new(),
            thinned: BTreeMap::new(),
            files: BTreeMap::new(),
            now: BTreeSet::new(),
            held: BTreeMap::new(),
            leaving: BTreeSet::new(),
            unswept: whole > i64::MIN,
            all: true,
        }
    }

    /// Whether the minute that starts at `start` is kept: every one from the mark on, and the first of its hour.
    fn keeps(&self, start: i64) -> bool {
        start >= self.whole || self.minutes.range(hour_of(start)..start).next().is_none()
    }

    pub(super) fn weighs(&mut self, start: i64, stored: &[u8]) {
        self.minutes.insert(start, stored.len() as u64);
    }

    /// Up to where the minutes of `day` are thinned.
    pub(super) fn thinned(&self, day: i64) -> Option<i64> {
        self.thinned.get(&day).copied()
    }

    fn weight(&self) -> Weight {
        let files = self
            .files
            .iter()
            .filter(|(k, _)| !self.held.contains_key(*k));
        let files: Vec<u64> = files.map(|(_, f)| f.size.max(LEAST_WEIGHT)).collect();
        let minutes = self.minutes.values().map(|n| (*n).max(LEAST_WEIGHT));
        Weight {
            minutes: self.minutes.len() as u64,
            files: files.len() as u64,
            bytes: minutes.sum::<u64>() + files.iter().sum::<u64>(),
            thinned: Some(self.whole).filter(|at| *at > i64::MIN),
            over: false,
        }
    }

    /// The oldest hour with more than one minute, and its first; none of the last whole hour before the newest minute,
    /// nor of what comes after it.
    fn next_hour(&self) -> Option<(i64, i64)> {
        let newest = *self.minutes.keys().next_back()?;
        let mut first: Option<i64> = None;
        for start in self.minutes.range(self.whole..).map(|(s, _)| *s) {
            let hour = hour_of(start);
            if hour + 2 * HOUR > newest {
                return None;
            }
            match first {
                Some(first) if hour_of(first) == hour => return Some((hour, first)),
                _ => first = Some(start),
            }
        }
        None
    }

    /// Whether a kept minute needs `file`.
    fn needed(&self, file: &GroundFile) -> bool {
        let to = file.to.unwrap_or(i64::MAX);
        to >= file.from && self.minutes.range(file.from..=to).next().is_some()
    }
}

impl<S: Store> Shelf<S> {
    /// Reads the mark, as a run opens. One that cannot be read is none: every minute is made again.
    pub(super) fn read_mark(&mut self) -> R<()> {
        let mark = self.store.get(&format!("{}{KEPT}", self.prefix))?;
        self.kept = Kept::new(mark.and_then(|o| mark_of(&o.bytes)).unwrap_or(i64::MIN));
        Ok(())
    }

    /// The history is made again from its first part.
    pub(super) fn made_again(&mut self) {
        self.kept = Kept::new(self.kept.whole);
    }

    /// Takes the files of large grounds that came to hand with the minute that starts at `from`, told up to `to`, and
    /// the names of all that the grounds name `now`. A start names all of a ground's again, so the store is asked once
    /// which it has; the others are stored before the first kept minute that may need them ([`Shelf::admits`]).
    pub fn take_files(
        &mut self,
        (files, now): (Vec<File>, BTreeSet<Hash>),
        from: i64,
        to: i64,
    ) -> R<()> {
        if files.is_empty() {
            return Ok(());
        }
        let under = format!("{}{GROUNDS}", self.prefix);
        let there = match &mut self.grounds {
            Some(there) => there,
            none => none.insert(self.store.list(&under)?.into_iter().collect()),
        };
        let key = |hash: &Hash| format!("{under}{}", replica::encode::to_hex(&hash.to_bytes()));
        let now: BTreeSet<String> = now.iter().map(key).collect();
        let kept = &mut self.kept;
        for gone in kept.now.difference(&now) {
            if let Some(f) = kept.files.get_mut(gone) {
                f.to = Some(to);
            }
        }
        for (hash, file) in files {
            let key = key(&hash);
            let size = file.len() as u64;
            let known = kept.files.entry(key.clone());
            let known = known.or_insert(GroundFile {
                size,
                from,
                to: None,
            });
            known.to = (!now.contains(&key)).then_some(to);
            if !there.contains(&key) {
                kept.held.insert(key, file);
            }
        }
        kept.now = now;
        Ok(())
    }

    /// Whether the minute that starts at `start` is written: not one that the mark says is gone. Before one that is, the
    /// files it may need.
    pub fn admits(&mut self, start: i64) -> R<bool> {
        if self.kept.keeps(start) {
            while let Some((key, file)) = self.kept.held.first_key_value() {
                immutable_store(&self.store, key, file)?;
                // It may have been on its way out, and is named again.
                self.older.remove(key);
                self.grounds.get_or_insert_default().insert(key.clone());
                self.kept.held.pop_first();
            }
            return Ok(true);
        }
        let to = hour_of(start) + HOUR;
        let kept = &mut self.kept;
        let said = kept.thinned.entry(day_of(start)).or_insert(to);
        *said = to.max(*said);
        // A file that no later minute can name is never stored.
        let files = &mut kept.files;
        kept.held.retain(|key, _| {
            let last = files.get(key).and_then(|f| f.to).unwrap_or(i64::MAX);
            let later = last >= start.saturating_add(WINDOW);
            if !later {
                files.remove(key);
            }
            later
        });
        Ok(false)
    }

    /// Takes the bundles `gone` out of the index of `day`, which is written again where that changes it.
    pub(super) fn unname(&mut self, day: i64, gone: &BTreeSet<String>) -> R<()> {
        let without = |ix: &DayIndex| {
            let mut ix = ix.clone();
            ix.bundles.retain(|(_, k, _)| !gone.contains(k));
            ix
        };
        if let Some((ix, etag)) = self.day.as_ref().filter(|(ix, _)| ix.day == day) {
            let (was, now) = (ix.clone(), without(ix));
            if now != was {
                self.day = Some((now, etag.clone()));
                let written = self.write_index();
                if let (Err(_), Some((ix, _))) = (&written, &mut self.day) {
                    *ix = was;
                }
                written?;
            }
            return Ok(());
        }
        let key = self.index_key(day);
        let Some(old) = self.store.get(&key)? else {
            return Ok(());
        };
        let was = DayIndex::read(&old.bytes)?;
        let mut now = without(&was);
        if now != was {
            now.thinned = self.thinned_of(day, now.thinned);
            now.unsure = self.unsure_of(&now);
            self.notes_unsure(day, &now.unsure);
            put(&self.store, &key, &now.to_bytes()?, Some(&old.etag))?;
            self.writes.indexes += 1;
        }
        Ok(())
    }

    /// Up to where the index of `day` says its minutes are thinned; `said`: what it said before. While a start makes the
    /// history again, the rows it has not come to are the last run's, so what that said of them stays until it has (#12168).
    pub(super) fn thinned_of(&self, day: i64, said: Option<i64>) -> Option<i64> {
        let ahead = |to: &i64| self.catching && self.reached.is_none_or(|r| r < *to);
        self.kept.thinned(day).max(said.filter(ahead))
    }

    /// Whether the mark, and not another run, takes the bundle that starts at `start`: it waits as an older copy does
    /// ([`Shelf::let_go`]), for a reader may come for it.
    pub(super) fn thins(&self, start: i64) -> bool {
        !self.kept.keeps(start)
    }

    /// Whether `key` is on its way out by the mark.
    fn thinning(&self, key: &str) -> bool {
        let name = hashed_start(key).or(key.rsplit('/').next());
        let start = name.and_then(|n| n.parse::<i64>().ok());
        start.is_none_or(|start| start < self.kept.whole)
    }

    /// #10378: what the history weighs, and one step of its thinning when that is more than `most`: the mark, then the
    /// oldest hour's minutes but the first out of their day's index, once `may` allows it; or, once those are gone from
    /// the store, the files that no kept minute needs. What goes waits with the older copies of open minutes, so
    /// [`Shelf::let_go`] removes it, a few at a time and a while after its name went. One hour is in hand at a time, and
    /// none before the run has made again every minute it found. Without a limit no hour is thinned; what the mark says
    /// is finished all the same.
    pub fn thin(&mut self, most: Option<u64>, may: impl FnOnce(&S) -> R<()>) -> R<Weight> {
        let mut is = self.kept.weight();
        let newest = self.kept.minutes.keys().next_back().copied();
        let behind = || self.stale.values().any(|f| Some(f.start) != newest);
        if !self.kept.all || behind() || self.older.keys().any(|k| self.thinning(k)) {
            return Ok(is);
        }
        if std::mem::take(&mut self.kept.unswept) && self.sweep() {
            return Ok(is);
        }
        if most.is_none_or(|most| is.bytes <= most) {
            return Ok(is);
        }
        let Some((hour, first)) = self.kept.next_hour() else {
            is.over = true;
            return Ok(is);
        };
        may(&self.store)?;
        let (day, to) = (day_of(hour), hour + HOUR);
        self.mark(to)?;
        self.kept.thinned.insert(day, to);
        // Kept until the index is written: a write whose answer is lost may have been done, and names none of them.
        let rows = match self.day.as_ref().filter(|(ix, _)| ix.day == day) {
            Some((ix, _)) => ix.bundles.clone(),
            None => match self.store.get(&self.index_key(day))? {
                Some(old) => DayIndex::read(&old.bytes)?.bundles,
                None => Vec::new(),
            },
        };
        let goes = |start: i64| first < start && start < to;
        let keys = rows.into_iter().filter(|(s, _, _)| goes(*s));
        self.kept.leaving.extend(keys.map(|(_, k, _)| k));
        let leaving = self.kept.leaving.clone();
        self.unname(day, &leaving)?;
        self.kept.leaving.clear();
        let leaving = leaving.into_iter().map(|k| (k, Older::Unnamed));
        self.older.extend(leaving);
        self.kept.whole = to;
        self.kept.minutes.retain(|start, _| !goes(*start));
        self.kept.unswept = true;
        Ok(is)
    }

    /// Sends every file of a large ground in the store that no kept minute needs on its way out; whether any was.
    fn sweep(&mut self) -> bool {
        let Some(there) = &mut self.grounds else {
            return false;
        };
        let kept = &mut self.kept;
        let needed = |key: &String| kept.files.get(key).is_some_and(|f| kept.needed(f));
        let gone: Vec<String> = there.iter().filter(|k| !needed(k)).cloned().collect();
        for key in &gone {
            // Out of what this run counts on before it is gone: named again, it is stored again.
            there.remove(key);
            kept.files.remove(key);
        }
        let any = !gone.is_empty();
        self.older
            .extend(gone.into_iter().map(|k| (k, Older::Unnamed)));
        any
    }

    /// Writes the mark, never back: before `to` only the first minute of each hour is kept.
    fn mark(&self, to: i64) -> R<()> {
        let key = format!("{}{KEPT}", self.prefix);
        let old = self.store.get(&key)?;
        let was = old.as_ref().and_then(|o| mark_of(&o.bytes));
        if was.is_some_and(|was| was >= to) {
            return Ok(());
        }
        let mark = Value::Map(BTreeMap::from([(1, Value::Uint(1)), (2, int(to))]));
        put(
            &self.store,
            &key,
            &enc(&mark)?,
            old.as_ref().map(|o| o.etag.as_str()),
        )?;
        Ok(())
    }
}
