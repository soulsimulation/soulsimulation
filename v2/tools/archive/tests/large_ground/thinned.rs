//! #10378: the oldest hours of a saved history keep only their first minute once a world has a limit. What stays draws
//! as it did, what a start or an end in the middle leaves is the same, and without a limit nothing goes: in a world with
//! a large ground and in a small one, in a world of its own and in a fork.
#![allow(clippy::disallowed_methods)] // Starts for made-up times; no clock is read after them.

use super::*;
use archive::thin::{KEPT, Weight};
use replica::history::DayIndex;
use std::time::{Duration, Instant};

const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const GRACE: Duration = Duration::from_secs(60);

/// A world's history in parts, and how its archiver opens.
struct Told {
    name: &'static str,
    header: Header,
    root: Id,
    kind: Name,
    /// A fork's; and its folder.
    base: Option<Base>,
    dir: Option<std::path::PathBuf>,
    parts: Vec<Vec<u8>>,
}

impl Drop for Told {
    fn drop(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Edits of the ground from 21:00 of the first day to 03:59 of the next, `(time, tile, how much higher)`. A tile is raised
/// for the last minute of an hour alone, and the first of the next, which puts it back, still begins with it. Another is
/// raised and put back the same way each hour, so its files are named again and again; and one another way each hour, for
/// ten minutes, whose files no other hour names. One hour has a single minute.
fn edits() -> Vec<(i64, At, i32)> {
    let mut out = Vec::new();
    for h in 21..=27 {
        let mut at = |minute: i64, tile, up| out.push((h * HOUR + minute * MINUTE, tile, up));
        if h == 25 {
            at(20, (-4, -4), 5);
            continue;
        }
        at(0, (-8, -8), i32::from(h == 21));
        at(1, (-4, -4), 100 + h as i32);
        at(2, (3, 3), 500);
        at(10, (3, -8), 300 + h as i32);
        at(20, (3, -8), 0);
        at(30, (3, 3), 0);
        at(59, (-8, -8), 700 + h as i32);
    }
    out
}

/// A ground of its own and a fork's, each large and small; the forks' folders are those of `test` alone.
fn told(test: &str) -> Vec<Told> {
    let mut out = Vec::new();
    for (large, rows) in [(true, ground(8, 7)), (false, ground(3, 3))] {
        let mut w = World::new(true);
        let made = w.entry(20 * HOUR + 59 * MINUTE, vec![w.create(rows.clone())]);
        let mut parts = vec![w.part(&made)];
        for (at, place, up) in edits() {
            let change = w.rows(vec![tile(place, up)], None);
            let e = w.entry(at - w.at, vec![change]);
            parts.push(w.part(&e));
        }
        out.push(Told {
            name: if large { "large" } else { "small" },
            header: w.header.clone(),
            root: w.root,
            kind: w.place(),
            base: None,
            dir: None,
            parts,
        });
        let mut fork = Fork::new(&format!("thinned-{test}-{large}"), &rows);
        let mut parts = vec![fork.world.head.clone()];
        for (at, place, up) in edits() {
            let change = fork.rows(vec![tile(place, up)]);
            parts.push(fork.part(at, change));
        }
        out.push(Told {
            name: if large { "large fork" } else { "small fork" },
            header: fork.world.header.clone(),
            root: w.root,
            kind: w.place(),
            base: Some(fork.base),
            dir: Some(fork.dir),
            parts,
        });
    }
    out
}

impl Told {
    fn is_large(&self) -> bool {
        self.name.starts_with("large")
    }

    fn opened<S: Store + Clone>(&self, store: S) -> Result<Archiver<S>, Refusal> {
        match &self.base {
            Some(base) => Archiver::open_based(store, PREFIX, base),
            None => Archiver::open(store, PREFIX, &self.header, self.root, self.kind.clone()),
        }
    }

    /// A start as a served world makes it: every part taken, and the open minute published.
    fn started<S: Store + Clone>(&self, store: S) -> Result<Archiver<S>, Refusal> {
        let mut a = self.opened(store)?;
        a.catching_up()?;
        for (n, p) in self.parts.iter().enumerate() {
            a.push(n as u64, p.clone())?;
        }
        a.caught_up()?;
        a.publish_open()?;
        Ok(a)
    }

    /// A start in `store`, and then the world stands still until nothing more goes; ended after `left` writes and
    /// removals. And the keys it took.
    fn ended(
        &self,
        store: &Memory,
        most: Option<u64>,
        left: usize,
    ) -> (Result<Weight, Refusal>, Vec<String>) {
        let (left, took) = (RefCell::new(left), RefCell::default());
        let to = Ending {
            store,
            left: &left,
            took: &took,
        };
        let end = self.started(to).and_then(|mut a| stands(&mut a, most));
        (end, took.into_inner())
    }

    /// [`Told::ended`], not ended.
    fn whole(&self, store: &Memory, most: Option<u64>) -> Weight {
        self.ended(store, most, usize::MAX).0.expect("lives")
    }
}

/// The world stands still under the limit `most` until nothing more goes.
fn stands<S: Store + Clone>(a: &mut Archiver<S>, most: Option<u64>) -> Result<Weight, Refusal> {
    let (mut at, mut was, mut still) = (Instant::now(), Weight::default(), 0);
    while still < 4 {
        at += GRACE;
        let is = a.shelf.thin(most, |_| Ok(()))?;
        let gone = a.shelf.let_go(at, GRACE, |_| BTreeSet::new(), |_| Ok(()))?;
        still = if gone == 0 && is == was { still + 1 } else { 0 };
        was = is;
    }
    Ok(was)
}

type Held = BTreeMap<String, Vec<u8>>;

fn held(store: &Memory) -> Held {
    let read = |k: String| {
        let bytes = store.get(&k).expect("get").expect("listed").bytes;
        (k, bytes)
    };
    let keys = store.list(PREFIX).expect("lists").into_iter();
    keys.map(read).collect()
}

fn is_index(key: &str) -> bool {
    key.contains("/bundles/") && key.ends_with("/index")
}

/// The rows of every day's index, and up to where each day is thinned.
fn rows(held: &Held) -> (BTreeMap<i64, String>, BTreeMap<i64, i64>) {
    let (mut rows, mut thinned) = (BTreeMap::new(), BTreeMap::new());
    for (_, bytes) in held.iter().filter(|(k, _)| is_index(k)) {
        let ix = DayIndex::read(bytes).expect("an index");
        thinned.extend(ix.thinned.map(|at| (ix.day, at)));
        rows.extend(ix.bundles.into_iter().map(|(s, k, _)| (s, k)));
    }
    (rows, thinned)
}

/// The minutes that stay of `all` when every hour that may be thinned is, and by day where the thinning ends.
fn expected(all: &BTreeMap<i64, String>) -> (BTreeMap<i64, String>, BTreeMap<i64, i64>) {
    let newest = *all.keys().next_back().expect("a minute");
    let hour = |at: i64| at.div_euclid(HOUR) * HOUR;
    let first = |at: i64| all.range(hour(at)..).next().map(|(s, _)| *s) == Some(at);
    let stays = |at: i64| first(at) || hour(at) + 2 * HOUR > newest;
    let (stay, go): (BTreeMap<_, _>, BTreeMap<_, _>) =
        all.clone().into_iter().partition(|(at, _)| stays(*at));
    let mut thinned = BTreeMap::new();
    for at in go.keys() {
        thinned.insert(at.div_euclid(DAY), hour(*at) + HOUR);
    }
    (stay, thinned)
}

fn file_key(hash: &[u8]) -> String {
    format!("{PREFIX}history/f/{}", to_hex(hash))
}

/// The keys of the files that the bundle `key` names, all of them read from `held`.
fn files_of(held: &Held, key: &str) -> BTreeSet<String> {
    let bytes = bundle_body(&held[key]).expect("inflates");
    let v = decode(&bytes).expect("decodes").value;
    let mut named = Vec::new();
    grounds(&v, &mut named);
    let mut out = BTreeSet::new();
    for field in named {
        let Value::Map(m) = field else { unreachable!() };
        let Value::Array(sheets) = &m[&2] else {
            unreachable!()
        };
        for s in sheets {
            let Value::Array(s) = s else { panic!("a name") };
            let Value::Bytes(hash) = &s[2] else {
                panic!("a hash")
            };
            let key = file_key(hash);
            if out.contains(&key) {
                continue;
            }
            let at = (number(&s[0]), number(&s[1]));
            let sheet = held.get(&key).expect("a sheet that a bundle names");
            let squares = Sheet::read(at, hash, sheet).expect("a sheet").squares;
            out.extend(squares.iter().map(|q| file_key(&q.hash.to_bytes())));
            out.insert(key);
        }
    }
    out
}

/// Every minute that an index names is there, and every file that a minute there names.
fn draws(held: &Held, what: &str) {
    for key in rows(held).0.values() {
        assert!(held.contains_key(key), "{what}: {key} is named and gone");
    }
    let bundles = held.keys().filter(|k| k.contains("/bundles/"));
    for key in bundles.filter(|k| !is_index(k)) {
        for file in files_of(held, key) {
            assert!(held.contains_key(&file), "{what}: {key} names {file}");
        }
    }
}

#[test]
fn i10378_without_a_limit_or_under_it_nothing_goes() {
    for w in told("limit") {
        let store = Memory::default();
        w.whole(&store, None);
        let all = held(&store);
        assert_eq!(rows(&all).0.len(), w.parts.len(), "{}", w.name);
        let weighs = w.whole(&store, Some(u64::MAX));
        assert!(held(&store) == all, "{}: under its limit", w.name);
        assert_eq!((weighs.thinned, weighs.over), (None, false));
        assert_eq!(weighs.minutes as usize, w.parts.len());
        let files = all.keys().filter(|k| k.contains("/history/f/")).count();
        assert_eq!((weighs.files as usize, files > 0), (files, w.is_large()));
        // Exactly at it nothing goes either, and one byte less is one hour.
        w.whole(&store, Some(weighs.bytes));
        assert!(held(&store) == all, "{}: at its limit", w.name);
        let less = w.whole(&store, Some(weighs.bytes - 1));
        assert!(!less.over && less.bytes < weighs.bytes, "{less:?}");
        assert!(less.minutes >= weighs.minutes - 6, "{less:?}");
    }
}

/// Each minute that stays is the bytes it was and has every file it names; the archive and the list of events are whole.
/// A start leaves it so, one into a store that holds the mark alone makes the same, and one without the mark brings every
/// minute back.
#[test]
fn i10378_the_first_minute_of_an_hour_draws_as_it_did_and_the_mark_alone_says_what_is_gone() {
    for w in told("mark") {
        let name = w.name;
        let (all, store) = (Memory::default(), Memory::default());
        w.whole(&all, None);
        let weighs = w.whole(&store, Some(1));
        let (all, kept) = (held(&all), held(&store));
        let ((was, _), (now, thinned)) = (rows(&all), rows(&kept));
        let (stay, ends) = expected(&was);
        assert!(was.len() - stay.len() >= 12, "{name}: {} go", stay.len());
        assert_eq!(now, stay, "{name}");
        assert_eq!(thinned, ends, "{name}: what the days' indexes say");
        assert_eq!(ends.len(), 2, "{name}: over two days");
        assert_eq!(weighs.thinned, ends.values().max().copied(), "{name}");
        assert_eq!(weighs.minutes as usize, now.len(), "{name}");
        assert!(weighs.over, "{name}: no hour is left to thin");
        draws(&kept, name);
        let mark = format!("{PREFIX}{KEPT}");
        for (key, bytes) in &all {
            let public = key.contains("/bundles/") || key.contains("/history/f/");
            match kept.get(key) {
                _ if is_index(key) => {}
                Some(there) => assert!(there == bytes, "{name}: {key} is another"),
                None => assert!(public, "{name}: {key} is gone"),
            }
        }
        let more = kept.keys().filter(|k| !all.contains_key(*k));
        assert_eq!(more.collect::<Vec<_>>(), [&mark], "{name}");
        let files = |h: &Held| h.keys().filter(|k| k.contains("/history/f/")).count();
        assert_eq!(weighs.files as usize, files(&kept), "{name}");
        if w.is_large() {
            assert!(files(&kept) + 4 <= files(&all), "{name}: files go too");
        }
        // Nothing comes back with a start, whatever its limit.
        for most in [None, Some(1), Some(u64::MAX)] {
            w.whole(&store, most);
            assert!(held(&store) == kept, "{name}: started with {most:?}");
        }
        let empty = Memory::default();
        empty.put(&mark, &kept[&mark], When::Absent).expect("puts");
        w.whole(&empty, None);
        assert!(held(&empty) == kept, "{name}: made by the mark alone");
        store.delete(&mark).expect("deletes");
        w.whole(&store, None);
        assert!(held(&store) == all, "{name}: every minute is back");
    }
}

/// Ended at any write or removal of the thinning, what is there draws, and the next start finishes it.
#[test]
fn i10378_an_end_in_the_middle_leaves_nothing_half() {
    for w in told("end") {
        let whole = Memory::default();
        let (end, took) = w.ended(&whole, Some(1), usize::MAX);
        end.expect("lives");
        let whole = held(&whole);
        let begins = took.iter().position(|k| k.ends_with(KEPT));
        let begins = begins.expect("the mark is written before anything goes");
        let sort = |n: usize| -> &str {
            let of = ["/f/", "/index", KEPT].into_iter();
            of.into_iter().find(|s| took[n].contains(s)).unwrap_or("")
        };
        // Wherever it goes from one sort of key to another; in a small ground's first hour, everywhere.
        let next = (begins + 1..took.len()).find(|n| took[*n].ends_with(KEPT));
        let next = next.expect("a second hour goes");
        let ends: Vec<usize> = (begins + 1..took.len())
            .filter(|n| sort(*n) != sort(*n - 1) || !w.is_large() && *n < next)
            .collect();
        assert!(ends.len() >= 8, "{}: {}", w.name, ends.len());
        for left in ends {
            let what = format!("{}, ended after {left} of {}", w.name, took.len());
            let store = Memory::default();
            let end = w.ended(&store, Some(1), left).0.expect_err("ended");
            assert_eq!(end.name, "ended");
            draws(&held(&store), &what);
            // Started without a limit, what the mark says is finished, and what stays draws.
            w.whole(&store, None);
            let now = held(&store);
            draws(&now, &what);
            let (rows, thinned) = rows(&now);
            let last = thinned.values().max().copied().expect("thinned");
            assert!(
                rows.range(..last)
                    .all(|(at, _)| rows.range(at.div_euclid(HOUR) * HOUR..*at).next().is_none()),
                "{what}: one minute an hour before the mark"
            );
            let bundles = now.keys().filter(|k| k.contains("/bundles/"));
            let bundles = bundles.filter(|k| !is_index(k)).cloned();
            let named: BTreeSet<String> = rows.into_values().collect();
            assert_eq!(bundles.collect::<BTreeSet<_>>(), named, "{what}");
            w.whole(&store, Some(1));
            assert!(held(&store) == whole, "{what}: as one never ended");
        }
    }
}

/// Who read a day's index finds each minute it names for a minute more, and each file of a minute read for a minute after
/// that; and nothing goes, nor any index or mark is written, for one who does not hold the world's claim.
#[test]
fn i10378_a_reader_in_the_middle_finds_what_it_came_for() {
    for w in told("reader") {
        let all = Memory::default();
        w.whole(&all, None);
        let all = held(&all);
        let with_files = |key: String| {
            let files = files_of(&all, &key);
            (key, files)
        };
        let of: BTreeMap<String, BTreeSet<String>> =
            rows(&all).0.into_values().map(with_files).collect();
        let store = Memory::default();
        let (left, took) = (RefCell::new(usize::MAX), RefCell::default());
        let to = Ending {
            store: &store,
            left: &left,
            took: &took,
        };
        let mut a = w.started(to).expect("starts");
        let taken = || -> Result<(), Refusal> {
            Err(Refusal {
                name: "claim-taken",
                detail: "another holds it".into(),
            })
        };
        let before = held(&store);
        let refused = a.shelf.thin(Some(1), |_| taken()).expect_err("refused");
        assert_eq!(refused.name, "claim-taken");
        assert!(held(&store) == before, "{}: not its claim", w.name);
        let began = Instant::now();
        let mut readers = std::collections::VecDeque::new();
        let mut last = 0;
        for five in 0..240u64 {
            let at = Duration::from_secs(five * 5);
            a.shelf.thin(Some(1), |_| Ok(())).expect("thins");
            let gone = a
                .shelf
                .let_go(began + at, GRACE, |_| BTreeSet::new(), |_| Ok(()))
                .expect("lets go");
            last = if gone > 0 { five } else { last };
            let there: BTreeSet<String> = store.list(PREFIX).expect("lists").into_iter().collect();
            // One who reads the indexes now comes for the minutes they name, one who reads a minute for its files.
            let read = |k: &String| (k.clone(), store.get(k).expect("get").expect("there").bytes);
            let indexes: Held = there.iter().filter(|k| is_index(k)).map(read).collect();
            let mut comes_for: BTreeSet<String> = rows(&indexes).0.into_values().collect();
            let files = there.iter().filter_map(|k| of.get(k)).flatten();
            comes_for.extend(files.cloned());
            readers.push_back((at, comes_for));
            while readers.front().is_some_and(|(then, _)| *then + GRACE <= at) {
                readers.pop_front();
            }
            for (then, comes_for) in &readers {
                let gone = comes_for.difference(&there).next();
                assert_eq!(gone, None, "{}: read at {then:?}, now {at:?}", w.name);
            }
        }
        assert!(last > 0 && last < 230, "{}: done after {last}", w.name);
        assert_eq!(rows(&held(&store)).0, expected(&rows(&all).0).0);
    }
}

/// Two archivers when the claim changes hands: the first had taken an hour out of its day's index, and what it had asked
/// leave for still goes while the second opens. The second goes by the mark, so it counts on none of it.
#[test]
fn i10378_a_claim_that_changes_hands_in_the_middle_loses_no_minute() {
    for w in told("claim") {
        let store = Memory::default();
        let (left, took) = (RefCell::new(usize::MAX), RefCell::default());
        let to = Ending {
            store: &store,
            left: &left,
            took: &took,
        };
        let mut first = w.started(to).expect("starts");
        first.shelf.thin(Some(1), |_| Ok(())).expect("thins");
        let began = Instant::now();
        let none = |_: &Ending| BTreeSet::new();
        first
            .shelf
            .let_go(began, GRACE, none, |_| Ok(()))
            .expect("waits");
        let mut second = w.started(to).expect("starts");
        let gone = first
            .shelf
            .let_go(began + GRACE, GRACE, none, |_| Ok(()))
            .expect("goes");
        assert!(gone > 0, "{}", w.name);
        second.publish_open().expect("publishes");
        draws(&held(&store), w.name);
        drop((first, second));
        w.whole(&store, Some(1));
        let whole = Memory::default();
        w.whole(&whole, Some(1));
        assert!(held(&store) == held(&whole), "{}", w.name);
    }
}

/// A start over a history that is there whole, given a limit, thins nothing before it has made every minute again: it
/// does not know yet what the later ones need.
#[test]
fn i10378_a_start_thins_nothing_before_it_has_come_through() {
    for w in told("start") {
        let store = Memory::default();
        w.whole(&store, None);
        let whole: BTreeSet<String> = held(&store).into_keys().collect();
        let (left, took) = (RefCell::new(usize::MAX), RefCell::default());
        let to = Ending {
            store: &store,
            left: &left,
            took: &took,
        };
        let mut a = w.opened(to).expect("opens");
        let mut at = Instant::now();
        for (n, p) in w.parts.iter().enumerate() {
            a.push(n as u64, p.clone()).expect("archives");
            a.shelf.thin(Some(1), |_| Ok(())).expect("weighs");
            at += GRACE;
            a.shelf
                .let_go(at, GRACE, |_| BTreeSet::new(), |_| Ok(()))
                .expect("lets go");
            let now: BTreeSet<String> = store.list(PREFIX).expect("lists").into_iter().collect();
            assert!(now == whole, "{}: after part {n}", w.name);
        }
        a.publish_open().expect("publishes");
        stands(&mut a, Some(1)).expect("stands still");
        let never_whole = Memory::default();
        w.whole(&never_whole, Some(1));
        assert!(held(&store) == held(&never_whole), "{}", w.name);
    }
}
