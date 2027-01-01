//! #12168: a world that starts makes its public history again from its first record. Until it is through, what the days'
//! indexes answer for a moment is what they answered before, or they say that they may not tell of it yet: never an older
//! minute as if it were the one asked for.

use archive::Archiver;
use archive::live::{Edge, Said};
use archive::script;
use directoryd::directory::store::{Memory, Object, Store, Tag, When, md5};
use replica::effects::Header;
use replica::encode::Name;
use replica::history::DayIndex;
use replica::history::events::ClosedKinds;
use replica::ids::Id;
use replica::tree::Tree;
use std::cell::RefCell;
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

struct World {
    header: Header,
    root: Id,
    kind: Name,
    parts: Vec<Vec<u8>>,
}

impl World {
    fn new() -> World {
        let made = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));
        let logged = Rc::clone(&made);
        let logger = Box::new(move |b: &[u8]| logged.borrow_mut().push(b.to_vec()));
        let mut w = script::world(1, 2, Some(logger));
        let steps = 0..MINUTES as u64 * 3;
        for t in steps.filter(|t| !(40..45).contains(&(t / 3 % 50))) {
            script::tick(&mut w, t * 400, 2, 30 * 400);
        }
        let node = w.tree.node(w.tree.root()).expect("a root");
        let parts = made.borrow().clone();
        World {
            header: w.header.clone(),
            root: node.id(),
            kind: node.kind().clone(),
            parts,
        }
    }

    fn open<'a>(&self, store: &'a Served) -> Archiver<&'a Served> {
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
    let mut edge = Edge::new(&tree, &w.header, ClosedKinds::default(), None);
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
    assert!(a.found().is_some());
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

/// An edge whose first whole minute comes after the last one saved: what lies between stays unsure until it is made again.
#[test]
fn i12168_what_lies_before_the_latest_minutes_is_not_told_as_still() {
    let w = World::new();
    let truth = index(&w.saved(w.parts.len()));
    let store = w.saved(w.parts.len() / 2);
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    tx.send(edge(&w, w.parts.len() * 3 / 4, w.parts.len()).1)
        .unwrap();
    let mut before = usize::MAX;
    for (n, p) in w.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).unwrap();
        // The indexes are written when the history is published, now and then as a served world does.
        if n % 7 == 0 || n + 1 == w.parts.len() {
            a.publish_open().unwrap();
        }
        let unsure = says(&index(&store), &truth);
        assert!(unsure <= before, "ever fewer: part {n}");
        before = unsure;
        if n == 0 {
            assert!((200..300).contains(&unsure), "{unsure}");
            let ix = index(&store);
            assert!(ix.tells_of(MINUTES * MINUTE - 1), "the latest are there");
        }
    }
    assert_eq!(before, 0);
    ends(&mut a);
    assert_eq!(index(&store).bundles, truth.bundles);
}

/// An edge that ends, or panics, leaves nothing of its own behind, and the days say again what they may not tell of.
#[test]
fn i12168_an_edge_that_ends_takes_its_minutes_with_it() {
    let w = World::new();
    let store = w.saved(w.parts.len() / 2);
    let mut a = w.open(&store);
    a.catching_up().unwrap();
    let was = public(&store);
    let (tx, rx) = std::sync::mpsc::channel();
    a.follow(rx);
    tx.send(edge(&w, w.parts.len() / 2 - 9, w.parts.len()).1)
        .unwrap();
    a.push(0, w.parts[0].clone()).unwrap();
    assert!(public(&store) != was);
    drop(tx);
    a.push(1, w.parts[1].clone()).unwrap();
    let (now, left) = (index(&store), DayIndex::read(&was[INDEX]).unwrap());
    // The half minute that the last run ended in was the edge's whole one, and is made again with the rest.
    let last = left.bundles.len() - 1;
    assert_eq!(now.bundles, left.bundles[..last]);
    assert_eq!(now.unsure, [(left.bundles[last - 1].0, None)]);
    for key in public(&store).keys() {
        assert!(was.contains_key(key) || key.contains("/history/"), "{key}");
    }
    // And the run goes on to the end as ever.
    for (n, p) in w.parts.iter().enumerate().skip(2) {
        a.push(n as u64, p.clone()).unwrap();
    }
    ends(&mut a);
    assert!(public(&store) == public(&w.saved(w.parts.len())));
}
