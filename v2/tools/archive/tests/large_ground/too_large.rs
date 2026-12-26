//! A minute in which more is changed than a stored minute may hold: it is left out of the saved history, and every other
//! minute is byte for byte what it is without it; also where an older build had stored it, and in a fork.

use super::*;
use archive::{TOO_LARGE, WINDOW, bundle_body_named, bundle_stored, seek};
use replica::history::{Bundle, DayIndex};

const SECOND: i64 = 1_000_000;
const FIELD: u64 = 200;
/// The most bytes a stored bundle may inflate to.
const MOST: usize = 144 << 20;
const DAY_INDEX: &str = "bundles/00000000/index";

/// A world's history in parts and how its archiver opens: a small change in each of four minutes, and in the second,
/// after its first part, four more of `large` bytes each.
struct Told {
    header: Header,
    root: Id,
    kind: Name,
    land: Id,
    fork: Option<Fork>,
    parts: Vec<Vec<u8>>,
    /// How many parts there are up to the last large one.
    large: usize,
}

impl Told {
    fn new(fork: Option<&str>, large: usize) -> Told {
        let n = Value::Uint;
        let bytes = |i: u8| Value::Bytes(vec![i; large]);
        let at = |minute: i64, second: i64| minute * MINUTE + second * SECOND;
        let mut told = vec![(at(0, 0), n(1)), (at(1, 1), n(2))];
        told.extend((0..4u8).map(|i| (at(1, 2 + i64::from(i)), bytes(i))));
        told.extend([(at(1, 9), n(3)), (at(2, 1), n(4)), (at(3, 1), n(5))]);
        let mut w = World::new(false);
        let mut fork = fork.map(|name| Fork::new(name, &ground(1, 1)));
        let mut parts = match &fork {
            Some(fork) => vec![fork.world.head.clone()],
            None => {
                let made = w.entry(0, vec![w.create(ground(1, 1))]);
                vec![w.part(&made)]
            }
        };
        let large = parts.len() + 6;
        for (at, to) in told {
            parts.push(match &mut fork {
                Some(fork) => {
                    let set = Change::Set {
                        node: fork.land,
                        field: FIELD,
                        to,
                        by: None,
                    };
                    // Past the parent's last moment.
                    fork.part(at + 60 * MINUTE, set)
                }
                None => {
                    let e = w.entry(at - w.at, vec![w.set(FIELD, to)]);
                    w.part(&e)
                }
            });
        }
        Told {
            header: fork.as_ref().map_or(&w.header, |f| &f.world.header).clone(),
            root: w.root,
            kind: w.place(),
            land: fork.as_ref().map_or(w.land, |f| f.land),
            fork,
            parts,
            large,
        }
    }

    fn opened<S: Store + Clone>(&self, store: S) -> Archiver<S> {
        match &self.fork {
            Some(fork) => Archiver::open_based(store, PREFIX, &fork.base),
            None => Archiver::open(store, PREFIX, &self.header, self.root, self.kind.clone()),
        }
        .expect("opens")
    }

    /// The history of the parts up to `to`, as a start makes it again; and the minutes it says it left out.
    fn started(&self, store: &Memory, to: usize) -> Vec<i64> {
        let (left, took) = (RefCell::new(usize::MAX), RefCell::default());
        let mut a = self.opened(Ending {
            store,
            left: &left,
            took: &took,
        });
        for (n, p) in self.parts[..to].iter().enumerate() {
            a.push(n as u64, p.clone()).expect("archives");
        }
        a.publish_open().expect("publishes");
        a.left_out()
    }

    /// What the field said at `at`, by a seek in the store.
    fn said(&self, store: &Memory, at: i64) -> Value {
        let state = seek(&store, PREFIX, &self.header, at).expect("a minute");
        state.state.nodes[&self.land].fields[&FIELD].clone()
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        if let Some(fork) = &self.fork {
            let _ = std::fs::remove_dir_all(&fork.dir);
        }
    }
}

/// The minutes that the day's index names, by start; each is there, and reads. None before the first index.
fn minutes(store: &Memory) -> BTreeMap<i64, (String, [u8; 32])> {
    let Some(ix) = store.get(&format!("{PREFIX}{DAY_INDEX}")).expect("get") else {
        return BTreeMap::new();
    };
    let rows = DayIndex::read(&ix.bytes).expect("reads");
    let rows = rows.bundles.into_iter();
    rows.map(|(start, key, hash)| {
        let stored = store.get(&key).expect("get").expect("a named minute");
        let body = bundle_body(&stored.bytes).expect("inflates");
        assert_eq!(
            Bundle::read_named(&body, &hash).expect("reads").start,
            start
        );
        (start, (key, hash))
    })
    .collect()
}

/// A minute from `start` as an older build stored it, with `bytes` in it: its key, its hash and what is stored.
fn older(header: &Header, start: i64, bytes: usize) -> (String, [u8; 32], Vec<u8>) {
    let nothing = Value::Map([(1, Value::Array(vec![])), (2, Value::Array(vec![]))].into());
    let view = Value::Map([(8, Value::Array(vec![Value::Bytes(vec![7; bytes])]))].into());
    let made = Bundle::new(header.hash().to_bytes(), start, WINDOW, nothing, view);
    let made = made.expect("a bundle");
    let key = format!(
        "{PREFIX}bundles/00000000/{start:020}-{}",
        to_hex(&made.hash())
    );
    (key, made.hash(), bundle_stored(&made))
}

#[test]
fn a_minute_too_large_is_left_out_and_the_history_goes_on() {
    for fork in [None, Some("too-large-fork")] {
        let small = Told::new(fork, 40);
        let plain = Memory::default();
        assert!(small.started(&plain, small.parts.len()).is_empty());
        let plain = minutes(&plain);
        let starts: Vec<i64> = plain.keys().copied().collect();
        drop(small);
        let told = Told::new(fork, 40 << 20);
        let all = told.parts.len();
        let [.., first, large, next, last] = starts[..] else {
            panic!("{starts:?}")
        };
        let without = || {
            let mut rows = plain.clone();
            rows.remove(&large);
            rows
        };

        // The world as it runs: its open minute published small, then too large, and then the next ones.
        let store = Memory::default();
        let mut a = told.opened(&store);
        let push = |a: &mut Archiver<&Memory>, parts: std::ops::Range<usize>| {
            for n in parts {
                a.push(n as u64, told.parts[n].clone()).expect("archives");
            }
            a.publish_open().expect("publishes");
        };
        push(&mut a, 0..told.large - 4);
        let begun = minutes(&store);
        assert_eq!(begun.keys().next_back(), Some(&large));
        push(&mut a, told.large - 4..told.large);
        assert_eq!(a.left_out(), [large], "said once");
        assert_eq!(minutes(&store), begun, "the minute as it began stays");
        push(&mut a, told.large..all);
        a.flush().expect("flushes");
        assert!(a.left_out().is_empty());
        let mut there = minutes(&store);
        assert_eq!(there.remove(&large).as_ref(), begun.get(&large));
        assert_eq!(
            there.keys().collect::<Vec<_>>(),
            without().keys().collect::<Vec<_>>()
        );
        for (start, (_, hash)) in without() {
            assert_eq!(there[&start].1, hash, "the minute at {start}");
        }
        drop(a);

        // An older build's store: the minute lies there whole, and the index names it.
        let (key, hash, stored) = older(&told.header, large, 160 << 20);
        store.put(&key, &stored, When::Absent).expect("puts");
        let at = format!("{PREFIX}{DAY_INDEX}");
        let old = store.get(&at).expect("get").expect("an index");
        let mut ix = DayIndex::read(&old.bytes).expect("reads");
        for row in ix.bundles.iter_mut().filter(|r| r.0 == large) {
            *row = (large, key.clone(), hash);
        }
        let bytes = ix.to_bytes().expect("bytes");
        store.put(&at, &bytes, When::Is(&old.etag)).expect("puts");

        // Started again, twice: the minute is gone, and nothing else is.
        let hashes = |rows: BTreeMap<i64, (String, [u8; 32])>| {
            let rows = rows.into_iter();
            rows.map(|(s, (_, h))| (s, h)).collect::<Vec<_>>()
        };
        for _ in 0..2 {
            assert_eq!(told.started(&store, all), [large]);
            assert_eq!(hashes(minutes(&store)), hashes(without()));
            assert!(store.get(&key).expect("get").is_none(), "it is removed");
        }
        // Played over the hole: as the minute before left it, and right again with the next.
        for (at, n) in [(first, 1), (large + 40 * SECOND, 1), (next, 4), (last, 5)] {
            let at = at + 2 * SECOND;
            assert_eq!(told.said(&store, at), Value::Uint(n), "at {at}");
        }
        // And made again from the archive alone.
        let fetched = fetch(&store, PREFIX).expect("fetched");
        let again = rebuild_bundles(&fetched, ClosedKinds::default()).expect("made again");
        let again: Vec<_> = again.iter().map(|b| (b.start, b.hash())).collect();
        let rows: Vec<_> = minutes(&store).into_iter().map(|(s, r)| (s, r.1)).collect();
        assert_eq!(again, rows);

        // Fed whole, as a start feeds it, it is left out as soon as it is too large, not when it is published.
        let store = Memory::default();
        let mut a = told.opened(&store);
        for n in 0..told.large {
            a.push(n as u64, told.parts[n].clone()).expect("archives");
        }
        assert_eq!(a.left_out(), [large]);
        drop(a);

        // A world that stopped in that minute, its newest: started twice there, and then it goes on.
        let store = Memory::default();
        told.started(&store, told.large - 4);
        store.put(&key, &stored, When::Absent).expect("puts");
        let mut before = without();
        before.retain(|start, _| *start < large);
        for _ in 0..2 {
            assert_eq!(told.started(&store, told.large), [large]);
            assert_eq!(hashes(minutes(&store)), hashes(before.clone()));
            assert!(store.get(&key).expect("get").is_none(), "it is removed");
        }
        assert_eq!(told.started(&store, all), [large]);
        assert_eq!(hashes(minutes(&store)), hashes(without()));
        assert!(store.get(&key).expect("get").is_none(), "it is removed");
    }
}

/// A minute that comes to exactly what one may hold is kept and reads, as ever; one byte more, and it is left out. The
/// reading and the making agree on which.
#[test]
fn the_largest_minute_that_reads_is_the_largest_that_is_made() {
    let made = |bytes: usize| {
        let mut w = World::new(false);
        let made = w.entry(0, vec![w.create(ground(1, 1))]);
        let set = w.entry(SECOND, vec![w.set(FIELD, Value::Bytes(vec![7; bytes]))]);
        let next = w.entry(MINUTE, vec![w.set(FIELD, Value::Uint(1))]);
        let parts = [made, set, next].map(|e| w.part(&e));
        let store = Memory::default();
        let mut a = Archiver::open(&store, PREFIX, &w.header, w.root, w.place()).expect("opens");
        for (n, p) in parts.into_iter().enumerate() {
            a.push(n as u64, p).expect("archives");
        }
        a.shelf.flush().expect("writes the index");
        let there = minutes(&store).remove(&0).map(|(key, _)| {
            let stored = store.get(&key).expect("get").expect("there").bytes;
            bundle_body(&stored).expect("inflates").len()
        });
        (there, a.left_out())
    };
    let (some, _) = made(MOST - (1 << 20));
    let room = MOST - some.expect("it fits");
    let bytes = MOST - (1 << 20) + room;
    assert_eq!(made(bytes - 1), (Some(MOST - 1), vec![]));
    assert_eq!(made(bytes), (Some(MOST), vec![]));
    assert_eq!(made(bytes + 1), (None, vec![0]));

    // What a store holds, whoever made it.
    let header = World::new(false).header;
    let (_, _, over) = older(&header, MINUTE, 1 << 20);
    let over = bundle_body(&over).expect("inflates").len() - (1 << 20);
    for (len, reads) in [(MOST - 1, true), (MOST, true), (MOST + 1, false)] {
        let (_, _, stored) = older(&header, MINUTE, len - over);
        match bundle_body(&stored) {
            Ok(body) => assert!(reads && body.len() == len, "{len}"),
            Err(e) => assert!(!reads && e.name == TOO_LARGE, "{len}: {e:?}"),
        }
    }
}

/// Too large is told from damaged: cut anywhere or with a bit changed, before the limit or past it, it is damaged.
#[test]
fn a_minute_too_large_is_not_a_damaged_one() {
    let header = World::new(false).header;
    let (key, _, stored) = older(&header, MINUTE, 160 << 20);
    let named = key.rsplit_once('-').map(|(_, hash)| hash);
    let fault = |stored: &[u8], named| bundle_body_named(stored, named).expect_err("refused");
    assert_eq!(bundle_body(&stored).expect_err("refused").name, TOO_LARGE);
    let e = fault(&stored, named);
    assert_eq!(e.name, TOO_LARGE);
    assert!(e.detail.len() < 100, "what it holds is not said");
    let other = "0a".repeat(32);
    assert_eq!(fault(&stored, Some(&other)).name, "history-inflate");
    let end = stored.len();
    for cut in [0, 1, end / 2, end - end / 20, end - 1] {
        let e = fault(&stored[..cut], None);
        assert_eq!(e.name, "history-inflate", "cut at {cut} of {end}");
        assert!(e.detail.len() < 100, "what it holds is not said");
    }
    // The last byte's lowest bit is of the mark that ends the file; those above it may say nothing.
    let inside = [0, 40, end / 2, end - end / 20].map(|at| (at, 0x10));
    for (at, bit) in inside.into_iter().chain([(end - 1, 1)]) {
        let mut bad = stored.clone();
        bad[at] ^= bit;
        let e = fault(&bad, named);
        assert_eq!(e.name, "history-inflate", "changed at {at} of {end}");
    }
}
