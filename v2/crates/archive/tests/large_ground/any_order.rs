//! #12168: a start makes the public history again while an edge tells of the latest minutes, and anything may happen
//! meanwhile, in any order: the process is killed at a write, the store refuses, the log differs, the edge ends, a large
//! ground is dug, midnight comes. After every write, and while nobody is at work, each moment a viewer is shown is the one
//! that a run over the whole log on an empty store shows, or he is told that it is not there yet.

use super::*;
use archive::live::{Edge, Found, Minutes};
use archive::{R, seek};
use directoryd::directory::store::{Tag, md5};
use replica::history::{DAY, DayIndex, day_of, seek::nearest};
use replica::views::Redactions;
use std::cell::Cell;
use std::sync::mpsc::{Receiver, Sender, channel};

const SECOND: i64 = MINUTE / 60;

/// splitmix64: the same round from the same seed on every machine.
struct Dice(Cell<u64>);

impl Dice {
    fn below(&self, n: u64) -> u64 {
        self.0.set(self.0.get().wrapping_add(0x9e37_79b9_7f4a_7c15));
        let mut z = self.0.get();
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    /// Once in `n` times.
    fn one_in(&self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// A world's whole log, and what the public is to be shown of it.
struct Log {
    header: Header,
    /// Of a world that is no copy.
    of: (Id, Name),
    /// Of a copied one.
    base: Option<Base>,
    parts: Vec<Vec<u8>>,
    at: Vec<i64>,
    /// Moments, and the state then.
    truth: Vec<(i64, State)>,
    /// Each day's minutes.
    days: BTreeMap<i64, Vec<(i64, String, [u8; 32])>>,
}

impl Log {
    /// Its first step comes some minutes before midnight, mostly.
    fn new(dice: &Dice, copied: bool) -> Log {
        let steps = 12 + dice.below(26) as usize;
        let midnight = 3 * DAY;
        let mut at = midnight - dice.below(15) as i64 * MINUTE - dice.below(60) as i64 * SECOND;
        if dice.one_in(4) {
            at -= DAY / 2;
        }
        let mut w = World::new(true);
        let mut fork = copied.then(|| {
            let name = format!("any-order-{}", dice.0.get());
            Fork::new(&name, &ground(8, 7))
        });
        let (mut parts, mut times) = (Vec::new(), Vec::new());
        let first = match &fork {
            Some(f) => f.world.head.clone(),
            None => {
                let e = w.entry(at, vec![w.create(ground(8, 7))]);
                w.part(&e)
            }
        };
        let read = Part::read(&first).expect("a part");
        let mut was = read.effects.iter().map(|e| e.envelope.at).max().unwrap();
        parts.push(first);
        times.push(was);
        for n in 0..steps {
            let after = [0, 1, 2, 5, 10, 20, 20, 40, 60, 75, 200][dice.below(11) as usize] * SECOND;
            at += after;
            let land = fork.as_ref().map_or(w.land, |f| f.land);
            let change = match dice.below(3) {
                0 => {
                    let place = (dice.below(8) as i64 - 4, dice.below(8) as i64 - 4);
                    Change::Rows {
                        node: land,
                        field: TILES,
                        rows: vec![tile(place, 100 + dice.below(900) as i32)],
                        len: None,
                    }
                }
                _ => Change::Set {
                    node: land,
                    field: 200,
                    to: Value::Uint(n as u64),
                    by: None,
                },
            };
            let part = match &mut fork {
                Some(f) => f.part(at, change),
                None => {
                    let e = w.entry(at - was, vec![change]);
                    w.part(&e)
                }
            };
            parts.push(part);
            times.push(at);
            was = at;
        }
        let mut log = Log {
            header: fork.as_ref().map_or(&w.header, |f| &f.world.header).clone(),
            of: (w.root, w.place()),
            base: fork.as_ref().map(|f| f.base.clone()),
            parts,
            at: times,
            truth: Vec::new(),
            days: BTreeMap::new(),
        };
        if let Some(f) = fork {
            let _ = std::fs::remove_dir_all(&f.dir);
        }
        let whole = Memory::default();
        let mut a = match &log.base {
            Some(base) => Archiver::open_based(&whole, PREFIX, base).expect("opens"),
            None => {
                let (root, kind) = log.of.clone();
                Archiver::open(&whole, PREFIX, &log.header, root, kind).expect("opens")
            }
        };
        for (n, p) in log.parts.iter().enumerate() {
            a.push(n as u64, p.clone()).expect("archives");
        }
        a.flush().expect("flushes");
        let mut moments = BTreeSet::new();
        for (n, at) in log.at.iter().enumerate().skip(1) {
            let next = log.at.get(n + 1).copied().unwrap_or(at + 3 * MINUTE);
            moments.extend([*at, (at + next) / 2, (next - 1).max(*at)]);
        }
        for at in moments {
            let is = seek(&whole, PREFIX, &log.header, at).expect("it is whole");
            log.truth.push((at, is.state));
        }
        log.days = days(&whole)
            .into_iter()
            .map(|(d, ix)| (d, ix.bundles))
            .collect();
        log
    }
}

/// The days' indexes that say anything.
fn days(store: &Memory) -> BTreeMap<i64, DayIndex> {
    let keys = store.list(&format!("{PREFIX}bundles/")).expect("lists");
    let keys = keys.iter().filter(|k| k.ends_with("/index"));
    let read = keys.map(|k| {
        let ix = DayIndex::read(&store.get(k).expect("get").expect("listed").bytes);
        let ix = ix.expect("reads");
        (ix.day, ix)
    });
    read.filter(|(_, ix)| !ix.bundles.is_empty() || !ix.unsure.is_empty())
        .collect()
}

/// An edge at work, which the archiver's store lets go on between two writes of it.
struct Working {
    edge: Edge,
    next: usize,
    told: bool,
    tx: Sender<Minutes>,
}

/// One world through several starts.
struct Round<'a> {
    log: &'a Log,
    dice: &'a Dice,
    store: Memory,
    /// How large an object of the private archive gets.
    target: usize,
    /// How many parts the log holds.
    has: Cell<usize>,
    /// How many writes more the process takes; at none it is killed.
    left: Cell<Option<u64>>,
    /// The last write is done and its answer lost.
    lost: Cell<bool>,
    edge: RefCell<Option<Working>>,
    /// The store's indexes were said to be unsure of all they may lack, and no start has caught up since.
    sure: Cell<bool>,
    /// Else: up to where the last run that had caught up had published.
    until: Cell<i64>,
    /// How many writes the store took, and the last look: nothing else changes what it shows.
    written: Cell<u64>,
    looked: Cell<Option<(u64, bool, i64)>>,
    /// The days' indexes at that look.
    days: RefCell<BTreeMap<i64, DayIndex>>,
    /// What was found right already: a minute as it was stored, and a moment of it.
    right: RefCell<BTreeSet<(String, String, i64)>>,
    /// The files that a stored minute names.
    files: RefCell<BTreeMap<(String, String), Vec<String>>>,
    seen: Cell<(u64, u64, u64)>,
    wrong: RefCell<Vec<String>>,
}

impl Round<'_> {
    /// What a viewer is shown now.
    fn looks(&self, what: &str) {
        let now = (self.written.get(), self.sure.get(), self.until.get());
        let before = self.looked.replace(Some(now));
        if before == Some(now) {
            return;
        }
        if before.is_none_or(|b| b.0 != now.0) {
            *self.days.borrow_mut() = days(&self.store);
        }
        let days = self.days.borrow();
        let mut there = BTreeMap::new();
        for (at, is) in &self.log.truth {
            if !self.sure.get() && *at >= self.until.get() {
                continue;
            }
            let (mut shown, mut seen, mut refused) = (None, self.seen.get(), false);
            for (_, ix) in days.range(..=day_of(*at)).rev() {
                refused = !ix.tells_of(*at);
                shown = nearest(ix, *at).filter(|_| !refused);
                if refused || shown.is_some() {
                    break;
                }
            }
            seen.0 += u64::from(shown.is_some());
            seen.1 += u64::from(refused);
            self.seen.set(seen);
            if refused {
                continue;
            }
            let say = |why: &str| {
                let from = (at - 3 * DAY) as f64 / MINUTE as f64;
                let to = self.has.get();
                let line = format!("{what}: {why} at {from:.2} min from midnight, log {to}");
                self.wrong.borrow_mut().push(line);
            };
            let Some((_, key, _)) = shown else {
                say("nothing");
                continue;
            };
            // Each minute is read once a look: how it is stored, or what is wrong with it.
            let minute = there.entry(key.clone()).or_insert_with(|| {
                let minute = self.store.get(key).expect("get");
                let minute = minute.ok_or("its minute is gone")?;
                let of = (key.clone(), minute.etag);
                let mut files = self.files.borrow_mut();
                let files = files.entry(of.clone());
                let files = files.or_insert_with(|| named(&self.store, &minute.bytes));
                let lacks = |f: &String| self.store.get(f).expect("get").is_none();
                match files.iter().any(lacks) {
                    true => Err("a ground's file lacks"),
                    false => Ok(of),
                }
            });
            let of = match minute {
                Ok(of) => of.clone(),
                Err(why) => {
                    say(why);
                    continue;
                }
            };
            let done = (of.0, of.1, *at);
            if !self.right.borrow().contains(&done) {
                match seek(&self.store, PREFIX, &self.log.header, *at) {
                    Ok(s) if s.state == *is => {
                        self.right.borrow_mut().insert(done);
                    }
                    Ok(_) => {
                        let rows = days.values().map(|ix| (ix.bundles.len(), &ix.unsure));
                        let rows: Vec<_> = rows.collect();
                        say(&format!("another moment, of {key}, {at} in {rows:?}"));
                    }
                    Err(e) => say(&format!("{}: {}", e.name, e.detail)),
                }
            }
        }
    }

    /// A write of the archiver's, `done` unless it is killed before it.
    fn writes<T>(&self, done: impl FnOnce() -> R<T>) -> R<T> {
        let killed = || Refusal {
            name: "killed",
            detail: String::new(),
        };
        match self.left.get() {
            Some(0) => return Err(killed()),
            Some(1) if self.lost.get() => {
                done()?;
                self.written.set(self.written.get() + 1);
                self.left.set(Some(0));
                self.looks("its answer lost");
                return Err(killed());
            }
            left => self.left.set(left.map(|n| n - 1)),
        }
        let done = done()?;
        self.written.set(self.written.get() + 1);
        self.looks("between two writes");
        self.goes_on(4);
        Ok(done)
    }

    /// The world and the edge go on meanwhile, once in `n` times each.
    fn goes_on(&self, n: u64) {
        if self.dice.one_in(n) {
            let has = self.has.get() + 1 + self.dice.below(3) as usize;
            self.has.set(has.min(self.log.parts.len()));
        }
        if self.dice.one_in(n) {
            self.edge_goes_on();
        }
        if self.dice.one_in(n * 12) {
            self.edge.take();
        }
    }

    fn edge_goes_on(&self) {
        let mut working = self.edge.borrow_mut();
        let Some(w) = &mut *working else { return };
        // Nothing is told before it has come to the log's end.
        let has = self.has.get();
        let to = match w.told {
            true => w.next.max(has - (self.dice.below(3) as usize).min(has)),
            false => has,
        };
        for n in w.next..to {
            w.edge.feed(n as u64, &self.log.parts[n]).expect("feeds");
        }
        w.next = w.next.max(to);
        let open = !w.told || self.dice.one_in(3);
        let made = w.edge.take(open).expect("takes");
        w.told = true;
        if w.tx.send(made).is_err() {
            *working = None;
        }
    }

    /// An edge for a start that `found` this, mostly from a checkpoint old enough.
    fn starts_edge(&self, found: Found) -> Option<Receiver<Minutes>> {
        if self.dice.one_in(6) {
            return None;
        }
        let has = self.has.get();
        let anchor = found.base.map(|_| found.newest);
        let joins = |n: &usize| Edge::first_whole(self.log.at[*n], anchor) <= found.newest;
        let old: Vec<usize> = (1..has).filter(joins).collect();
        let from = match old.len() {
            0 => has,
            _ if self.dice.one_in(8) => 1 + self.dice.below(has as u64) as usize,
            n => old[n - 1 - self.dice.below(n.min(6) as u64) as usize],
        };
        let (log, parts) = (self.log, &self.log.parts[..from]);
        let edge = match &log.base {
            Some(base) => {
                let mut tree = base.tree().expect("a tree");
                sim::checkpoint::replay(&mut tree, &log.header, parts, 0).expect("replays");
                let words = Redactions::default();
                Edge::based(
                    tree.to_state(),
                    &log.header,
                    Default::default(),
                    words,
                    &found,
                )
            }
            None => {
                let mut state = State::start(log.of.0, log.of.1.clone());
                for p in parts {
                    for e in &Part::read(p).expect("a part").effects {
                        state.apply_entry(&log.header, e).expect("applies");
                    }
                }
                Edge::new(state, &log.header, ClosedKinds::default(), None)
            }
        };
        let (tx, rx) = channel();
        *self.edge.borrow_mut() = Some(Working {
            edge,
            next: from,
            told: false,
            tx,
        });
        // Its first answer may be there at once.
        if self.dice.one_in(2) {
            self.edge_goes_on();
        }
        Some(rx)
    }

    /// From a start to its end, in order or not.
    #[allow(clippy::disallowed_methods)] // A time for `let_go`; no clock is read after it.
    fn lives(&self, last: bool) -> R<()> {
        let (log, all) = (self.log, self.log.parts.len());
        let bundles = self.store.list(&format!("{PREFIX}bundles/"))?;
        let had = bundles.iter().any(|k| !k.ends_with("/index"));
        let starts = |_: &&Self, found| {
            self.sure.set(had || self.sure.get());
            self.looks("as its open begins");
            Ok(self.starts_edge(found))
        };
        let mut a = match &log.base {
            Some(base) => {
                let (words, none) = (Redactions::default(), ClosedKinds::default());
                Archiver::open_based_keeping(self, PREFIX, base, words, none, None, Some(&starts))?
            }
            None => Archiver::open(self, PREFIX, &log.header, log.of.0, log.of.1.clone())?,
        };
        a.packer.set_target(self.target);
        a.catching_up()?;
        self.sure.set(had || self.sure.get());
        self.looks("as it begins");
        if let Some(found) = a.found()?
            && let Some(rx) = self.starts_edge(found)
        {
            a.follow(rx);
        }
        let (mut next, mut caught) = (
            a.source_cursor() as usize * usize::from(a.is_based()),
            false,
        );
        loop {
            self.goes_on(3);
            if last && next == self.has.get() {
                self.has.set((next + 1).min(all));
            }
            if next < self.has.get() {
                a.push(next as u64, log.parts[next].clone())?;
                next += 1;
            }
            self.looks("after a part");
            if next == self.has.get() && !caught {
                // All is taken that the log holds.
                caught = true;
                if had {
                    self.sure.set(false);
                    self.until.set(log.at[next - 1]);
                }
                assert_eq!(a.caught_up()?, had, "it made something again");
                self.looks("caught up");
            }
            if self.dice.one_in(4) {
                a.publish_open()?;
                if caught {
                    self.until.set(log.at[next - 1]);
                }
                self.looks("published");
            }
            if self.dice.one_in(6) {
                let (now, none) = (std::time::Instant::now(), std::time::Duration::ZERO);
                for _ in 0..2 {
                    a.shelf.let_go(now, none, |_| BTreeSet::new(), |_| Ok(()))?;
                }
                self.looks("older copies gone");
            }
            if last && next == all {
                break;
            }
            if !last && self.dice.one_in(60) {
                // A refusal that is none of the store's.
                let refused = a.push(next as u64, vec![0xff]);
                return refused.map_err(|e| Refusal {
                    name: "differs",
                    ..e
                });
            }
            if !last && self.dice.one_in(60) {
                break;
            }
        }
        // A world that ends in order hands on all that its log holds first.
        while next < self.has.get() {
            a.push(next as u64, log.parts[next].clone())?;
            next += 1;
        }
        let until = log.at[next.max(1) - 1];
        if had && !caught {
            self.sure.set(false);
            self.until.set(until);
        }
        a.flush()?;
        self.until.set(until);
        self.looks("ended in order");
        Ok(())
    }
}

/// The files that the grounds of a stored minute name, and those that these name.
fn named(store: &Memory, stored: &[u8]) -> Vec<String> {
    let v = decode(&bundle_body(stored).expect("inflates")).expect("decodes");
    let (mut fields, mut out) = (Vec::new(), Vec::new());
    grounds(&v.value, &mut fields);
    let key = |hash: &[u8]| format!("{PREFIX}history/f/{}", to_hex(hash));
    for field in fields {
        let Value::Map(m) = field else { continue };
        let Value::Array(sheets) = &m[&2] else {
            continue;
        };
        for s in sheets {
            let Value::Array(s) = s else { continue };
            let Value::Bytes(hash) = &s[2] else { continue };
            out.push(key(hash));
            if let Some(file) = store.get(&key(hash)).expect("get") {
                let at = (number(&s[0]), number(&s[1]));
                let sheet = Sheet::read(at, hash, &file.bytes).expect("a sheet");
                out.extend(sheet.squares.iter().map(|q| key(&q.hash.to_bytes())));
            }
        }
    }
    out
}

impl Store for Round<'_> {
    fn get(&self, key: &str) -> R<Option<Object>> {
        self.store.get(key)
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        self.writes(|| match (when, self.store.get(key)?) {
            // As `worldd` has it: a finished minute or a day's index of a start before is written over.
            (When::Absent, Some(old)) if old.bytes == bytes => Ok(old.etag),
            (When::Absent, Some(old)) if !key.contains("/archive/") && !key.contains('-') => {
                self.store.put(key, bytes, When::Is(&old.etag))
            }
            _ => self.store.put(key, bytes, when),
        })
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.store.list(prefix)
    }

    fn listed(&self, prefix: &str) -> R<Vec<(String, Tag)>> {
        let one = |k: String| {
            let bytes = self.store.get(&k)?.expect("listed").bytes;
            Ok((k, Tag(Some((bytes.len() as u64, md5(&bytes))))))
        };
        self.store.list(prefix)?.into_iter().map(one).collect()
    }

    fn delete(&self, key: &str) -> R<()> {
        self.writes(|| self.store.delete(key))
    }
}

/// How many moments were shown, how many were not there yet, how many starts a round had; and what was wrong.
fn round(seed: u64) -> ((u64, u64, u64), Vec<String>) {
    let dice = Dice(Cell::new(seed));
    let log = Log::new(&dice, seed % 3 == 2);
    let r = Round {
        log: &log,
        dice: &dice,
        store: Memory::default(),
        target: 1 << dice.below(16),
        has: Cell::new(2 + dice.below(log.parts.len() as u64 - 2) as usize),
        left: Cell::new(None),
        lost: Cell::new(false),
        edge: RefCell::new(None),
        sure: Cell::new(false),
        until: Cell::new(i64::MIN),
        written: Cell::default(),
        looked: Cell::default(),
        days: RefCell::default(),
        right: RefCell::default(),
        files: RefCell::default(),
        seen: Cell::default(),
        wrong: RefCell::default(),
    };
    let lives = 2 + dice.below(5);
    for life in 0..=lives {
        let last = life == lives;
        r.left
            .set((!last && !dice.one_in(5)).then(|| dice.below(60)));
        r.lost.set(dice.one_in(3));
        let ended = r.lives(last);
        r.edge.take();
        r.looks("nobody is at work");
        match ended {
            Err(e) if last || !["killed", "differs"].contains(&e.name) => {
                let line = format!("start {life} was refused: {}: {}", e.name, e.detail);
                r.wrong.borrow_mut().push(line);
            }
            _ => {}
        }
        let seen = r.seen.get();
        r.seen.set((seen.0, seen.1, seen.2 + 1));
    }
    let end = days(&r.store);
    let unsure = end.values().any(|ix| !ix.unsure.is_empty());
    let rows: BTreeMap<_, _> = end.into_iter().map(|(d, ix)| (d, ix.bundles)).collect();
    if unsure || rows != log.days {
        let line = "the end is not that of a run over the whole log".to_owned();
        r.wrong.borrow_mut().push(line);
    }
    (r.seen.get(), r.wrong.into_inner())
}

/// `ANY_ORDER_ROUNDS` plays more of them.
#[test]
fn i12168_whatever_happens_in_whatever_order_no_moment_is_shown_wrongly() {
    let rounds = std::env::var("ANY_ORDER_ROUNDS").ok();
    let rounds = rounds.map_or(40, |n| n.parse().expect("a number"));
    let (mut all, mut bad) = ((0, 0, 0), BTreeMap::new());
    let plays = |n: u64| (n..rounds).step_by(4).map(|seed| (seed, round(seed)));
    let played: Vec<_> = std::thread::scope(|s| {
        let hands = [0, 1, 2, 3].map(|n| s.spawn(move || plays(n).collect::<Vec<_>>()));
        let played = hands.into_iter().flat_map(|h| h.join().expect("plays"));
        played.collect()
    });
    for (seed, (seen, wrong)) in played {
        all = (all.0 + seen.0, all.1 + seen.1, all.2 + seen.2);
        if !wrong.is_empty() {
            bad.insert(seed, wrong);
        }
    }
    let (shown, not_yet, starts) = all;
    println!("{rounds} rounds, {starts} starts: {shown} moments shown, {not_yet} not yet");
    for (seed, wrong) in bad.iter().take(12) {
        println!("seed {seed}: {} wrong, first {}", wrong.len(), wrong[0]);
    }
    assert!(
        bad.is_empty(),
        "{} of {rounds} rounds show a wrong past",
        bad.len()
    );
    assert!(shown > not_yet / 20 && not_yet > 0, "both were asked");
}
