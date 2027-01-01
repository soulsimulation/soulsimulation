//! #12168: a world that starts makes its public history again from its first record. Until it is through, what the days'
//! indexes answer for a moment is what they answered before, or they say that they may not tell of it yet: never an older
//! minute as if it were the one asked for.

use archive::Archiver;
use archive::live::{Edge, Said};
use archive::script;
use directoryd::directory::store::{Memory, Object, Store, Tag, When, md5};
use replica::effects::{Header, Refusal, State};
use replica::encode::Name;
use replica::history::DayIndex;
use replica::history::events::ClosedKinds;
use replica::ids::Id;
use replica::tree::Tree;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const PREFIX: &str = "worlds/test/";
const INDEX: &str = "worlds/test/bundles/00000000/index";
const SECOND: i64 = 1_000_000;
const MINUTE: i64 = 60 * SECOND;
/// The minutes of the world's day: a step each 20 s, but for five still minutes in each fifty.
const MINUTES: i64 = 500;

/// A store that answers as a served world's does: its list says each object's MD5, and a public object that has no hash
/// in its key is written over.
#[derive(Default)]
struct Served(Memory);

impl Store for Served {
    fn get(&self, key: &str) -> archive::R<Option<Object>> {
        self.0.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> archive::R<String> {
        match self.0.put(key, bytes, when) {
            Err(e)
                if e.name == "precondition-failed"
                    && when == When::Absent
                    && !key.contains("/archive/")
                    && !key.contains('-') =>
            {
                let there = self.0.get(key)?.expect("it is there");
                self.0.put(key, bytes, When::Is(&there.etag))
            }
            done => done,
        }
    }
    fn list(&self, prefix: &str) -> archive::R<Vec<String>> {
        self.0.list(prefix)
    }
    fn listed(&self, prefix: &str) -> archive::R<Vec<(String, Tag)>> {
        let one = |k: String| {
            let bytes = self.0.get(&k)?.expect("listed").bytes;
            Ok((k, Tag(Some((bytes.len() as u64, md5(&bytes))))))
        };
        self.0.list(prefix)?.into_iter().map(one).collect()
    }
    fn delete(&self, key: &str) -> archive::R<()> {
        self.0.delete(key)
    }
}

/// A store whose process is killed after `left` writes more: each one after them is refused, and changes nothing.
struct Killed<'a> {
    of: &'a Served,
    left: Cell<usize>,
}

impl Killed<'_> {
    fn write(&self) -> archive::R<()> {
        let left = self.left.get().checked_sub(1);
        self.left.set(left.unwrap_or(0));
        left.map(|_| ()).ok_or_else(|| Refusal {
            name: "killed",
            detail: String::new(),
        })
    }
}

impl Store for Killed<'_> {
    fn get(&self, key: &str) -> archive::R<Option<Object>> {
        self.of.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> archive::R<String> {
        self.write()?;
        self.of.put(key, bytes, when)
    }
    fn list(&self, prefix: &str) -> archive::R<Vec<String>> {
        self.of.list(prefix)
    }
    fn listed(&self, prefix: &str) -> archive::R<Vec<(String, Tag)>> {
        self.of.listed(prefix)
    }
    fn delete(&self, key: &str) -> archive::R<()> {
        self.write()?;
        self.of.delete(key)
    }
}

struct World {
    header: Header,
    root: Id,
    kind: Name,
    parts: Vec<Vec<u8>>,
    /// The time of each part.
    at: Vec<i64>,
}

impl World {
    fn new() -> World {
        World::of(0..MINUTES as u64)
    }

    /// The world whose parts are of these minutes.
    fn of(minutes: std::ops::Range<u64>) -> World {
        let made = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
        let logged = Rc::clone(&made);
        let logger = Box::new(move |b: &[u8]| logged.borrow_mut().push(b.to_vec()));
        let mut w = script::world(1, 2, Some(logger));
        let steps = minutes.start * 3..minutes.end * 3;
        let steps = steps.filter(|t| !(40..45).contains(&(t / 3 % 50)));
        let steps: Vec<u64> = steps.collect();
        for t in &steps {
            script::tick(&mut w, t * 400, 2, 30 * 400);
        }
        let node = w.tree.node(w.tree.root()).expect("a root");
        let parts = made.borrow().clone();
        // What made the world comes before the first step, and counts as of its time.
        let made_it = vec![steps[0]; parts.len() - steps.len()];
        let at = made_it.iter().chain(&steps);
        let at = at.map(|t| *t as i64 * 20 * SECOND).collect();
        World {
            header: w.header.clone(),
            root: node.id(),
            kind: node.kind().clone(),
            parts,
            at,
        }
    }

    fn open<'a, S: Store>(&self, store: &'a S) -> Archiver<&'a S> {
        Archiver::open(store, PREFIX, &self.header, self.root, self.kind.clone()).expect("opens")
    }

    /// The history of a run on an empty store that took the first `parts` parts and was ended in order.
    fn saved(&self, parts: usize) -> Served {
        let store = Served::default();
        let mut a = self.open(&store);
        for (n, p) in self.parts[..parts].iter().enumerate() {
            a.push(n as u64, p.clone()).unwrap();
        }
        a.flush().unwrap();
        store
    }

    /// The world starts on `store` and makes its history again, as it is served, up to part `to`. After every part, what the
    /// day's index answers for any moment is what `truth` answers, or it says that it may not tell of it; how many
    /// moments it was unsure of, by part.
    fn starts(&self, store: &Served, to: usize, truth: &DayIndex) -> Vec<usize> {
        let mut a = self.open(store);
        a.catching_up().unwrap();
        let mut unsure = vec![says(&index(store), truth)];
        for (n, p) in self.parts[..to].iter().enumerate() {
            a.push(n as u64, p.clone()).unwrap();
            // Published now and then, between two steps of one minute too.
            if n % 7 == 0 {
                a.publish_open().unwrap();
            }
            unsure.push(says(&index(store), truth));
        }
        if to == self.parts.len() {
            ends(&mut a);
            assert_eq!(index(store).unsure, []);
        }
        unsure
    }

    /// [`World::starts`], its answers on the way not asked.
    fn starts_unasked(&self, store: &Served) {
        let mut a = self.open(store);
        a.catching_up().unwrap();
        for (n, p) in self.parts.iter().enumerate() {
            a.push(n as u64, p.clone()).unwrap();
            a.publish_open().unwrap();
        }
        ends(&mut a);
    }
}

/// Every part is fed, and the run ends in order. The open minute was published when all was taken, under its hash, and
/// that copy goes once the finished one is named, as in a world that is served.
#[allow(clippy::disallowed_methods)] // A start for made-up times; no clock is read after it.
fn ends(a: &mut Archiver<&Served>) {
    assert!(a.caught_up().unwrap());
    a.flush().unwrap();
    let now = std::time::Instant::now();
    let mut go = || {
        let grace = std::time::Duration::ZERO;
        a.shelf.let_go(now, grace, |_| BTreeSet::new(), |_| Ok(()))
    };
    assert_eq!(go().unwrap(), 0, "it is seen first");
    assert!(go().unwrap() <= 1, "one minute was open");
}

fn index(store: &Served) -> DayIndex {
    DayIndex::read(&store.get(INDEX).unwrap().expect("the day's index").bytes).unwrap()
}

/// The minute a reader takes for `at`: the last that starts at or before it.
fn minute(ix: &DayIndex, at: i64) -> Option<(i64, &str)> {
    let mut rows = ix.bundles.iter().rev();
    let row = rows.find(|(start, _, _)| *start <= at);
    row.map(|(start, key, _)| (*start, key.as_str()))
}

/// Every half minute of the day asked of `ix`; how many it is unsure of.
fn says(ix: &DayIndex, truth: &DayIndex) -> usize {
    let mut unsure = 0;
    for at in (0..MINUTES * 2).map(|n| n * MINUTE / 2) {
        if !ix.tells_of(at) {
            unsure += 1;
        } else {
            let minutes = at / MINUTE;
            // An open minute's key ends in its hash.
            let named =
                minute(ix, at).map(|(start, key)| (start, &key[..truth.bundles[0].1.len()]));
            assert_eq!(named, minute(truth, at), "at minute {minutes}");
        }
    }
    unsure
}

fn public(store: &Served) -> BTreeMap<String, Vec<u8>> {
    let keys = store.list(PREFIX).unwrap().into_iter();
    let keys = keys.filter(|k| !k.starts_with(&format!("{PREFIX}archive/")));
    keys.map(|k| (k.clone(), store.get(&k).unwrap().unwrap().bytes))
        .collect()
}

#[test]
fn i12168_a_day_of_500_minutes_answers_as_before_all_through_a_start() {
    let w = World::new();
    let store = w.saved(w.parts.len());
    let (truth, whole) = (index(&store), public(&store));
    assert_eq!(truth.bundles.len(), 450);

    // Stopped half way, and started again.
    for to in [w.parts.len() / 3, w.parts.len() / 2, w.parts.len()] {
        let unsure = w.starts(&store, to, &truth);
        assert!(unsure.iter().all(|n| *n <= 2), "only of the last minute");
    }
    assert!(
        public(&store) == whole,
        "as a run on an empty store leaves it"
    );
}

/// The world's store with the day's index `bytes`, just as a start has marked it.
fn short_store(w: &World, bytes: &[u8]) -> Served {
    let store = w.saved(w.parts.len());
    store.put(INDEX, bytes, When::Absent).unwrap();
    w.open(&store).catching_up().unwrap();
    store
}

/// What an older engine left when it was stopped before it was through: a list that names the first minutes only.
#[test]
fn i12168_a_list_cut_short_says_what_it_may_not_tell_of() {
    let w = World::new();
    let store = w.saved(w.parts.len());
    let (truth, whole) = (index(&store), public(&store));
    let mut short = truth.clone();
    short.bundles.truncate(100);
    let etag = store.get(INDEX).unwrap().unwrap().etag;
    let bytes = short.to_bytes().unwrap();
    store.put(INDEX, &bytes, When::Is(&etag)).unwrap();

    let unsure = w.starts(&store, w.parts.len(), &truth);
    // From the last minute it names on: that one may be half made.
    let after = truth.bundles[99].0;
    let asked = archive::seek(
        &short_store(&w, &bytes),
        PREFIX,
        &w.header,
        after + 5 * MINUTE,
    );
    assert_eq!(asked.err().map(|e| e.name), Some("history-not-yet"));
    assert_eq!(unsure[0] as i64, MINUTES * 2 - after / (MINUTE / 2));
    assert!(unsure.windows(2).all(|n| n[1] <= n[0]), "ever fewer");
    // Fewer on the way, and at the last record only what the list has still to be written for; `starts` says that the end
    // leaves none.
    assert!(unsure[unsure.len() / 2] < unsure[0] * 3 / 4);
    assert!(*unsure.last().unwrap() < 20);
    assert!(public(&store) == whole);
}

/// A world that was killed: its log goes on after what it had saved, its last minute there half made.
#[test]
fn i12168_what_a_killed_world_had_not_saved_is_not_told_as_still() {
    let w = World::new();
    let truth = index(&w.saved(w.parts.len()));
    let store = Served::default();
    let mut a = w.open(&store);
    let to = w.parts.len() * 2 / 3;
    for (n, p) in w.parts[..to].iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
    }
    a.publish_open().unwrap();
    drop(a);

    let unsure = w.starts(&store, w.parts.len(), &truth);
    assert!(
        unsure[0] > 300,
        "all from its last minute on: {}",
        unsure[0]
    );
    assert_eq!(index(&store).bundles, truth.bundles);
}

/// The minutes made again are published while one is half made: the whole one of the last run keeps its place.
#[test]
fn i12168_a_minute_half_made_again_never_takes_the_place_of_the_whole_one() {
    let w = World::new();
    let store = w.saved(w.parts.len());
    let truth = index(&store);
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    for (n, p) in w.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
        a.publish_open().unwrap();
        assert_eq!(index(&store).bundles, truth.bundles, "after part {n}");
    }
}

/// A minute that the remake has no more (a rule changed) leaves the list and the store once the run has passed it.
#[test]
fn i12168_a_minute_that_is_not_made_again_still_goes() {
    let w = World::new();
    let store = w.saved(w.parts.len());
    let whole = public(&store);
    // In a still minute, by the first run's own bytes of another one.
    let mut with = index(&store);
    let (_, key, hash) = with.bundles[0].clone();
    let (start, gone) = (
        42 * MINUTE,
        format!("{PREFIX}bundles/00000000/{:020}", 42 * MINUTE),
    );
    let bytes = store.get(&key).unwrap().unwrap().bytes;
    store.put(&gone, &bytes, When::Absent).unwrap();
    with.bundles.push((start, gone.clone(), hash));
    with.bundles.sort();
    let etag = store.get(INDEX).unwrap().unwrap().etag;
    let bytes = with.to_bytes().unwrap();
    store.put(INDEX, &bytes, When::Is(&etag)).unwrap();

    w.starts_unasked(&store);
    assert!(store.get(&gone).unwrap().is_none());
    assert!(public(&store) == whole);
}

/// The hours that the day's index says are thinned stay said while the rows of the last run stand there.
#[test]
fn i12168_what_a_day_has_thinned_stays_said_until_the_run_has_come_so_far() {
    let w = World::new();
    let store = w.saved(w.parts.len());
    let (truth, whole) = (index(&store), public(&store));
    let mut thinned = truth.clone();
    thinned.thinned = Some(240 * MINUTE);
    let etag = store.get(INDEX).unwrap().unwrap().etag;
    let bytes = thinned.to_bytes().unwrap();
    store.put(INDEX, &bytes, When::Is(&etag)).unwrap();
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    let mut said = Vec::new();
    for (n, p) in w.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
        if n % 50 == 0 {
            a.publish_open().unwrap();
            said.push(index(&store).thinned);
        }
    }
    // Said for the first half of the day, no longer once this run has made those hours again.
    let until = said
        .iter()
        .take_while(|t| **t == Some(240 * MINUTE))
        .count();
    let half = said.len() / 2;
    assert!(
        (half - 3..=half + 1).contains(&until),
        "{until} of {said:?}"
    );
    assert!(said[until..].iter().all(Option::is_none), "{said:?}");
    ends(&mut a);
    assert!(public(&store) == whole, "what this run says of it");
}

/// The world's tree as a checkpoint after the first `parts` parts has it.
fn checkpoint(w: &World, parts: usize) -> Tree {
    let mut tree = Tree::start(w.root, w.kind.clone());
    sim::checkpoint::replay(&mut tree, &w.header, &w.parts[..parts], 0).unwrap();
    tree
}

/// An edge from a checkpoint after `from` parts that has read up to part `to`, and what it says then.
fn edge(w: &World, from: usize, to: usize) -> (Edge, Said) {
    let tree = checkpoint(w, from);
    let mut edge = Edge::new(tree.to_state(), &w.header, ClosedKinds::default(), None);
    for (n, p) in w.parts[..to].iter().enumerate().skip(from) {
        edge.feed(n as u64, p).unwrap();
    }
    let said = Said::Minutes(edge.take(true).unwrap());
    (edge, said)
}

/// What is asked for most after a start, a minute ago, is there after the first part made again, and the day is whole:
/// what the edge made is what the remake makes, so no minute of it is sent twice, and the end is as without it.
#[test]
fn i12168_the_latest_minutes_are_there_while_the_rest_is_made_again() {
    let w = World::new();
    let whole_store = w.saved(w.parts.len());
    let (truth, whole) = (index(&whole_store), public(&whole_store));
    // Killed in the middle of a minute; its log goes on after what it had saved.
    let store = Served::default();
    let mut a = w.open(&store);
    let killed = w.parts.len() * 2 / 3;
    for (n, p) in w.parts[..killed].iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
    }
    a.publish_open().unwrap();
    drop(a);

    let mut a = w.open(&store);
    a.catching_up().unwrap();
    assert!(says(&index(&store), &truth) > 300);
    assert!(a.found().unwrap().is_some());
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    let last = w.parts.len() - 6;
    let (mut edge, said) = edge(&w, killed - 20, last);
    tx.send(said).unwrap();
    a.push(0, w.parts[0].clone()).unwrap();
    let latest = index(&store);
    assert_eq!(latest.unsure, [], "the day is whole");
    let starts = |ix: &DayIndex| ix.bundles.iter().map(|b| b.0).collect::<Vec<_>>();
    assert_eq!(starts(&latest), starts(&truth)[..starts(&latest).len()]);
    assert!(starts(&latest).len() >= starts(&truth).len() - 3);
    // The minutes before the open one are those of a run that was never stopped.
    let finished = latest.bundles.len() - 1;
    assert_eq!(latest.bundles[..finished], truth.bundles[..finished]);

    // The world goes on, and so does the edge.
    for (n, p) in w.parts.iter().enumerate().skip(last) {
        edge.feed(n as u64, p).unwrap();
        tx.send(Said::Minutes(edge.take(true).unwrap())).unwrap();
    }
    for (n, p) in w.parts.iter().enumerate().skip(1) {
        a.push(n as u64, p.clone()).unwrap();
        assert_eq!(index(&store).unsure, [], "after part {n}");
        assert_eq!(starts(&index(&store)), starts(&truth), "after part {n}");
    }
    let sent = a.shelf.writes.bundles;
    ends(&mut a);
    assert!(
        a.shelf.writes.bundles <= sent + 2,
        "the open minute at most"
    );
    #[allow(clippy::disallowed_methods)] // As in `ends`.
    let now = std::time::Instant::now();
    let grace = std::time::Duration::ZERO;
    for _ in 0..3 {
        a.shelf
            .let_go(now, grace, |_| BTreeSet::new(), |_| Ok(()))
            .unwrap();
    }
    assert!(public(&store) == whole, "as if it never stopped");
}

/// An edge whose first whole minute comes after the last one saved: none of its minutes is taken, or the next start, which
/// knows nothing of what lies between, would tell of it as still. The run makes them all in their order.
#[test]
fn i12168_latest_minutes_that_do_not_join_what_is_stored_are_not_taken() {
    let w = World::new();
    let truth = index(&w.saved(w.parts.len()));
    let store = w.saved(w.parts.len() / 2);
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    let was = index(&store);
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    tx.send(edge(&w, w.parts.len() * 3 / 4, w.parts.len()).1)
        .unwrap();
    for (n, p) in w.parts.iter().enumerate().take(5) {
        a.push(n as u64, p.clone()).unwrap();
        assert_eq!(index(&store), was);
    }
    assert!(tx.send(Said::Minutes(Default::default())).is_err());
    drop(a);

    // Killed there and started again, no moment is told of wrongly until all is made again, by an edge that does not join
    // either.
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    says(&index(&store), &truth);
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    tx.send(edge(&w, w.parts.len() - 20, w.parts.len()).1)
        .unwrap();
    for (n, p) in w.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
        if n % 7 == 0 {
            a.publish_open().unwrap();
        }
        says(&index(&store), &truth);
    }
    ends(&mut a);
    assert_eq!(index(&store).bundles, truth.bundles);
}

/// What the store shows a viewer for time `at`: none while it says that it may not tell of it yet.
fn shows(w: &World, store: &Served, at: i64) -> Option<State> {
    match archive::seek(store, PREFIX, &w.header, at) {
        Ok(seeked) => Some(seeked.state),
        Err(e) => {
            assert_eq!(e.name, "history-not-yet", "{at}: {}", e.detail);
            None
        }
    }
}

/// A world about midnight is killed at any write of its start, started again, killed again, and so on: whatever the store
/// was left with, no start tells of a moment wrongly, neither one with an edge nor one without, which goes by what the
/// store has, as the builds before there were edges. At the end the store is that of a world that never stopped.
#[test]
fn i12168_killed_at_any_write_no_later_start_tells_of_a_moment_wrongly() {
    let day = 24 * 60;
    let w = World::of(day - 15..day + 15);
    let all = w.parts.len();
    let whole_store = w.saved(all);
    let whole = public(&whole_store);
    let moments = w.at.iter().map(|at| at + 15 * SECOND);
    let truth: Vec<(i64, State)> = moments
        .map(|at| (at, shows(&w, &whole_store, at).expect("it is whole")))
        .collect();
    // Of the moments up to part `to`; how many are shown. A minute found right for a moment is asked for it once.
    let seen = RefCell::new(BTreeSet::new());
    let right = |store: &Served, to: usize, what: &str| {
        let read = |day: i64| {
            let of = store.get(&format!("{PREFIX}bundles/{day:08}/index"));
            let of = of.unwrap().map(|o| DayIndex::read(&o.bytes).unwrap());
            of.unwrap_or_default()
        };
        let days = [read(1), read(0)];
        let mut shown = 0;
        for (at, is) in &truth[..to] {
            let days = &days[usize::from(*at < day as i64 * MINUTE)..];
            let row = days.iter().find_map(|ix| minute(ix, *at));
            let (_, key) = row.expect("a minute for it");
            assert!(store.get(key).unwrap().is_some(), "{what}: {key} is gone");
            if days.iter().any(|ix| !ix.tells_of(*at)) {
                continue;
            }
            shown += 1;
            if seen.borrow_mut().insert((key.to_owned(), *at)) {
                let shows = shows(&w, store, *at);
                assert!(shows.as_ref() == Some(is), "{what}: wrong at {at}");
            }
        }
        shown
    };
    // Killed first in the middle of a minute before midnight; its log goes on.
    let saved = all / 4 + 1;
    let first = || {
        let store = Served::default();
        let mut a = w.open(&store);
        for (n, p) in w.parts[..saved].iter().enumerate() {
            a.push(n as u64, p.clone()).unwrap();
        }
        a.publish_open().unwrap();
        store
    };
    // A start whose edge goes on from part `from`, and has read up to part `to` when it first tells, killed after `left`
    // writes; whether it was.
    let starts = |store: &Served, from: usize, to: usize, left: usize| -> bool {
        let killed = Killed {
            of: store,
            left: Cell::new(left),
        };
        let run = || -> archive::R<()> {
            let mut a = w.open(&killed);
            a.catching_up()?;
            right(store, to, "it starts");
            let (tx, rx) = std::sync::mpsc::channel();
            a.follow(rx);
            let (mut edge, said) = edge(&w, from, to);
            let _ = tx.send(said);
            let mut tx = Some(tx);
            for (n, p) in w.parts.iter().enumerate().take(9) {
                a.push(n as u64, p.clone())?;
                let has = (to + n).min(all);
                right(store, has, "an edge tells");
                if n == 7 {
                    tx = None;
                }
                if let (Some(part), Some(tx)) = (w.parts.get(has), &tx) {
                    edge.feed(has as u64, part).unwrap();
                    let _ = tx.send(Said::Minutes(edge.take(true).unwrap()));
                }
            }
            Ok(())
        };
        run().is_err_and(|e| {
            assert_eq!(e.name, "killed", "{}", e.detail);
            true
        })
    };
    let middle = all / 2 + 6;
    let mut shown = BTreeSet::new();
    for left in 0.. {
        let store = first();
        // The edge joins what is stored, or does not, as `left` has it; then twice more, from later checkpoints.
        let was_killed = starts(&store, saved - 4, middle, left);
        for (round, from) in [middle + 6, middle - 6].into_iter().enumerate() {
            starts(&store, from, all - 12 + round * 3, left / 2 + 2);
        }
        let mut a = w.open(&store);
        a.catching_up().unwrap();
        shown.insert(right(&store, all, "without an edge"));
        if left % 9 == 0 || !was_killed {
            for (n, p) in w.parts.iter().enumerate() {
                a.push(n as u64, p.clone()).unwrap();
                right(&store, all, "made again");
            }
            ends(&mut a);
            a.flush().unwrap();
            // But for copies of an open minute, which a world that runs on lets go of (`Shelf::let_go`).
            let mut is = public(&store);
            is.retain(|k, _| whole.contains_key(k) || !k.contains('-'));
            let keys = is.keys().chain(whole.keys());
            let other: BTreeSet<&String> = keys.filter(|k| is.get(*k) != whole.get(*k)).collect();
            assert!(other.is_empty(), "killed after {left}: {other:?}");
        }
        if !was_killed {
            assert!(left > 20, "{left} writes");
            break;
        }
    }
    // Some were killed before an edge had told of anything, and some after.
    let most = shown.last().copied();
    assert!(most > shown.first().map(|n| n + 20), "{shown:?}");
}

/// An edge that ends, or panics: what it made stays, as good as what the last run left, and the day says again that it may
/// not tell of anything after it.
#[test]
fn i12168_the_minutes_of_an_edge_that_ends_stay() {
    let w = World::new();
    let truth = index(&w.saved(w.parts.len()));
    let store = w.saved(w.parts.len() / 2);
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    let to = w.parts.len() * 3 / 4;
    tx.send(edge(&w, w.parts.len() / 2 - 9, to).1).unwrap();
    a.push(0, w.parts[0].clone()).unwrap();
    let there = index(&store);
    assert_eq!(there.unsure, []);
    drop(tx);
    a.push(1, w.parts[1].clone()).unwrap();
    let now = index(&store);
    assert_eq!(now.bundles, there.bundles);
    let last = now.bundles.last().unwrap().0;
    assert_eq!(now.unsure, [(last, None)]);
    says(&now, &truth);
    // And the run goes on to the end as ever.
    for (n, p) in w.parts.iter().enumerate().skip(2) {
        a.push(n as u64, p.clone()).unwrap();
    }
    ends(&mut a);
    assert!(public(&store) == public(&w.saved(w.parts.len())));
}

/// A store that asks, after each write that it took, what a viewer is shown then.
struct Watched<'a> {
    of: &'a Served,
    looks: &'a dyn Fn(&str),
}

impl Store for Watched<'_> {
    fn get(&self, key: &str) -> archive::R<Option<Object>> {
        self.of.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> archive::R<String> {
        let done = self.of.put(key, bytes, when);
        (self.looks)(key);
        done
    }
    fn list(&self, prefix: &str) -> archive::R<Vec<String>> {
        self.of.list(prefix)
    }
    fn listed(&self, prefix: &str) -> archive::R<Vec<(String, Tag)>> {
        self.of.listed(prefix)
    }
    fn delete(&self, key: &str) -> archive::R<()> {
        let done = self.of.delete(key);
        (self.looks)(key);
        done
    }
}

/// A world stopped before midnight starts again after it, and its edge tells of both days at once: between no two writes is
/// the old day's last minute shown as still for a time whose minute is not stored yet.
#[test]
fn i12168_between_two_writes_about_midnight_no_moment_is_told_as_still() {
    let day = 24 * 60;
    let w = World::of(day - 15..day + 15);
    let all = w.parts.len();
    let whole = w.saved(all);
    let truth: Vec<(i64, State)> = (w.at.iter())
        .map(|at| at + 15 * SECOND)
        .map(|at| (at, shows(&w, &whole, at).expect("it is whole")))
        .collect();
    let store = Served::default();
    let mut a = w.open(&store);
    for (n, p) in w.parts[..all / 4 + 1].iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
    }
    a.publish_open().unwrap();
    drop(a);
    w.open(&store).catching_up().unwrap();
    // The edge has read up to here, twelve minutes after midnight.
    let to = all - 9;
    let (writes, shown) = (Cell::new(0), Cell::new(0));
    let looks = |key: &str| {
        writes.set(writes.get() + 1);
        shown.set(0);
        for (at, is) in &truth[..to] {
            if let Some(state) = shows(&w, &store, *at) {
                shown.set(shown.get() + 1);
                let n = writes.get();
                assert!(state == *is, "wrong at {at} after write {n}, {key}");
            }
        }
    };
    let watched = Watched {
        of: &store,
        looks: &looks,
    };
    let mut a = w.open(&watched);
    a.catching_up().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    tx.send(edge(&w, all / 4 - 3, to).1).unwrap();
    a.push(0, w.parts[0].clone()).unwrap();
    assert!(writes.get() > 10 && shown.get() > to - 3, "both days are told of");
    for (n, p) in w.parts[..to].iter().enumerate().skip(1) {
        a.push(n as u64, p.clone()).unwrap();
    }
}

/// The archiver ends by a refusal while the world goes on, and begins anew a while later or never (#9833): what its edge had
/// told of stays true, and the day tells of nothing after it.
#[test]
fn i12168_an_archiver_that_ends_leaves_no_word_that_grows_wrong() {
    let w = World::new();
    let truth = index(&w.saved(w.parts.len()));
    let store = w.saved(w.parts.len() / 2);
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    let was = says(&index(&store), &truth);
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    let to = w.parts.len() * 3 / 4;
    tx.send(edge(&w, w.parts.len() / 2 - 9, to).1).unwrap();
    for (n, p) in w.parts.iter().enumerate().take(5) {
        a.push(n as u64, p.clone()).unwrap();
    }
    assert!(a.push(5, vec![0xff]).is_err(), "a refusal ends it");
    drop(a);
    assert!(says(&index(&store), &truth) + 200 < was, "its edge had told");
}
