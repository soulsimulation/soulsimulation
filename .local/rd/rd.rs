//! A trial's, never merged: the new form of a dug ground against the old one, over changes of many kinds, and an end at
//! every write with either build before and after it.

use super::*;
use archive::seek;
use replica::edit::replaced_rows;
use replica::effects::NodeState;
use replica::history::timeline::Timeline;
use replica::history::{Bundle, DayIndex};
use replica::stream::public::OLD_WAY;

const SECOND: i64 = 1_000_000;
const LAST: i64 = 60 * MINUTE;
const PLAIN: u64 = 200;
const LIST: u64 = 201;

struct Chance(u64);
impl Chance {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// A tile of the page's own size: 65 heights a side.
fn wide(at: At, up: i32) -> Value {
    let y = |i: i64, j: i64| ((at.0 * 64 + i).rem_euclid(97) * 13 + (at.1 * 64 + j).rem_euclid(89) * 7) as i32 + up;
    let heights = (0..=64).flat_map(|j| (0..=64).flat_map(move |i| y(i, j).to_le_bytes())).collect();
    Value::Array(vec![int(at.0), int(at.1), Value::Bytes(heights), Value::Bytes(vec![0; 4096])])
}

fn place(v: &Value) -> At {
    let Value::Array(r) = v else { panic!("a row") };
    (number(&r[0]), number(&r[1]))
}

fn list(n: u64) -> Value {
    let row = |i: u64| Value::Array(vec![Value::Uint(i), Value::Uint(0), Value::Uint(if i == n % 9 { n } else { 0 })]);
    Value::Array((0..9).map(row).collect())
}

/// What was done, and how the ground stood after it.
struct Done {
    at: i64,
    rows: Vec<Value>,
    plain: Option<Value>,
    list: Option<Value>,
}

struct Tale {
    fork: Fork,
    parts: Vec<Vec<u8>>,
    done: Vec<Done>,
}

impl Tale {
    fn part(fork: &mut Fork, at: i64, changes: Vec<Change>) -> Result<Vec<u8>, Refusal> {
        let e = Effect {
            envelope: Envelope {
                sequence: fork.world.tree.next(),
                at,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: fork.land,
            },
            body: Body::Changes(changes.into_iter().map(|change| ChangeRec { change, rest: Rest::new() }).collect()),
            events: None,
            rest: Rest::new(),
        };
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(fork.world.header.hash().to_bytes())),
            (2, Value::Array(vec![e.to_value()])),
        ])))
        .expect("bytes");
        let read = Part::read(&bytes).expect("a part");
        fork.world.tree.apply(&fork.world.header, &read)?;
        Ok(bytes)
    }

    /// `many` changes; `late`: one in six is told at a time before the one before it; `digs`: only digs.
    fn new(name: &str, seed: u64, many: usize, late: bool, digs: bool) -> Tale {
        let mut c = Chance(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut rows: Vec<Value> = (0..16).map(|n| wide((n % 4, n / 4), 0)).collect();
        let mut fork = Fork::new(name, &rows);
        let land = fork.land;
        let set = |field, to| Change::Set { node: land, field, to, by: None };
        let (mut at, mut plain, mut of_list) = (LAST, None, None);
        let mut parts = vec![fork.world.head.clone()];
        let mut done = Vec::new();
        for n in 0..many {
            let before = at;
            at += match c.below(12) {
                0 => 0,
                1 => 61 * SECOND,
                _ => 1 + c.below(6 * SECOND as u64) as i64,
            };
            let some = |c: &mut Chance, rows: &mut Vec<Value>, k: u64| {
                let mut told = BTreeMap::new();
                for _ in 0..k {
                    let i = c.below(rows.len() as u64) as usize;
                    rows[i] = wide(place(&rows[i]), 500 * c.below(5) as i32);
                    told.insert(i, rows[i].clone());
                }
                told.into_values().collect::<Vec<_>>()
            };
            let what = if digs { 0 } else { c.below(15) };
            let changes = match what {
                0..=6 => {
                    let k = 1 + if c.below(4) == 0 { c.below(14) } else { c.below(3) };
                    vec![fork.rows(some(&mut c, &mut rows, k))]
                }
                7 if rows.len() < 24 => {
                    rows.push(wide((40 + n as i64, 1), 100));
                    vec![set(TILES, Value::Array(rows.clone()))]
                }
                8 if rows.len() > 9 => {
                    let i = c.below(rows.len() as u64) as usize;
                    rows.remove(i);
                    vec![set(TILES, Value::Array(rows.clone()))]
                }
                9 => {
                    plain = Some(Value::Uint(n as u64));
                    vec![set(PLAIN, plain.clone().unwrap())]
                }
                10 | 11 => {
                    of_list = Some(list(n as u64));
                    vec![set(LIST, of_list.clone().unwrap())]
                }
                12 => {
                    plain = Some(Value::Uint(n as u64));
                    let dug = some(&mut c, &mut rows, 1);
                    vec![fork.rows(dug), set(PLAIN, plain.clone().unwrap())]
                }
                13 => {
                    let (a, b) = (some(&mut c, &mut rows, 1), some(&mut c, &mut rows, 1));
                    vec![fork.rows(a), fork.rows(b)]
                }
                _ => {
                    some(&mut c, &mut rows, 1);
                    vec![set(TILES, Value::Array(rows.clone()))]
                }
            };
            // A reader takes a record up to a second older than the one before it (#10251).
            let told_at = if late && n > 0 && c.below(6) == 0 { before - 900_000 } else { at };
            at = at.min(if told_at < before { before } else { at });
            parts.push(Tale::part(&mut fork, told_at, changes).expect("applies"));
            done.push(Done { at, rows: rows.clone(), plain: plain.clone(), list: of_list.clone() });
        }
        Tale { fork, parts, done }
    }

    /// Archived by one build from where the store stands, ended at the write after `left`.
    fn run(&self, store: &Memory, old: bool, left: usize, opens: u64) -> (Result<(), Refusal>, usize) {
        OLD_WAY.set(old);
        let (left, took) = (RefCell::new(left), RefCell::default());
        let to = Ending { store, left: &left, took: &took };
        let all = || {
            let mut a = Archiver::open_based(to, PREFIX, &self.fork.base)?;
            for n in a.source_cursor()..self.parts.len() as u64 {
                a.push(n, self.parts[n as usize].clone())?;
                if opens > 0 && n % opens == 0 {
                    a.publish_open()?;
                }
            }
            a.flush()
        };
        let end = all();
        OLD_WAY.set(false);
        (end, took.into_inner().len())
    }

    /// Each moment sought in the store: how many are right, how many are not there. One that is wrong fails.
    fn sought(&self, store: &Memory, what: &str) -> (usize, usize) {
        let (mut right, mut none) = (0, 0);
        for (i, d) in self.done.iter().enumerate() {
            if self.done.get(i + 1).is_some_and(|n| n.at == d.at) {
                continue;
            }
            let Ok(s) = seek(store, PREFIX, &self.fork.world.header, d.at) else {
                none += 1;
                continue;
            };
            let f = &s.state.nodes[&self.fork.land].fields;
            let Some(Value::Array(now)) = f.get(&TILES) else { panic!("{what}: no tiles") };
            let now = by_place(now);
            let of = |w: &Done| now == by_place(&w.rows) && f.get(&PLAIN) == w.plain.as_ref() && f.get(&LIST) == w.list.as_ref();
            // A minute not saved yet, or an older copy of the open one: the moment before it that is.
            if of(d) {
                right += 1;
            } else {
                let was = self.done[..i].iter().any(of);
                let begun = now == by_place(&(0..16).map(|n| wide((n % 4, n / 4), 0)).collect::<Vec<_>>());
                assert!(was || begun, "{what}: moment {i} is a ground that never was");
                none += 1;
            }
        }
        (right, none)
    }
}

impl Drop for Tale {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.fork.dir);
    }
}

/// The minutes that the days' indexes name, by start: each is there and is the one it is named for.
fn minutes(store: &Memory) -> BTreeMap<i64, (Vec<u8>, [u8; 32])> {
    let mut out = BTreeMap::new();
    for key in store.list(&format!("{PREFIX}bundles/")).expect("lists") {
        if !key.ends_with("/index") {
            continue;
        }
        let ix = store.get(&key).expect("get").expect("listed");
        for (start, key, hash) in DayIndex::read(&ix.bytes).expect("reads").bundles {
            let stored = store.get(&key).expect("get").expect("a named minute is there");
            let body = bundle_body(&stored.bytes).expect("inflates");
            assert_eq!(Bundle::read_named(&body, &hash).expect("is the one named").start, start);
            out.insert(start, (body, hash));
        }
    }
    out
}

type Nodes = BTreeMap<Id, NodeState>;
fn played(t: &Timeline) -> Vec<(i64, Nodes)> {
    let mut now = t.initial.clone();
    let mut out = vec![(t.from, now.clone())];
    for m in &t.transitions {
        now.extend(m.nodes.clone());
        for id in &m.removed {
            now.remove(id);
        }
        for (id, (field, rows)) in &m.rows {
            let n = now.get_mut(id).expect("a node it knows");
            let to = replaced_rows(n.fields.get(field), rows).expect("rows it has");
            n.fields.insert(*field, to);
        }
        out.push((m.at, now.clone()));
    }
    out
}

fn both(name: &str, seeds: std::ops::Range<u64>, late: bool) {
    let out = std::env::var_os("RD_OUT").map(std::path::PathBuf::from);
    let (mut some, mut others, mut moments, mut stale, mut late_ones, mut compared) = (0, 0, 0, 0, 0, 0);
    for seed in seeds {
        let t = Tale::new(&format!("{name}-{seed}"), seed, 40, late, false);
        let (new, old) = (Memory::default(), Memory::default());
        t.run(&new, false, usize::MAX, seed % 4).0.expect("the new way");
        t.run(&old, true, usize::MAX, seed % 4).0.expect("the old way");
        if !late {
            let (a, b) = (t.sought(&new, "new"), t.sought(&old, "old"));
            assert_eq!((a.1, b.1), (0, 0), "seed {seed}: every moment is there");
            moments += a.0;
        }
        let (a, b) = (minutes(&new), minutes(&old));
        assert!(a.keys().eq(b.keys()), "seed {seed}: the same minutes");
        let header = t.fork.world.header.stored();
        for (i, (start, (body, hash))) in a.iter().enumerate() {
            let (other, their) = &b[start];
            let end = start + archive::WINDOW;
            let one = Timeline::read(header, body, hash, *start, end).expect("the new reads");
            let two = Timeline::read(header, other, their, *start, end).expect("the old reads");
            let rows = |t: &Timeline| t.transitions.iter().flat_map(|m| m.rows.values()).map(|(f, _)| *f).collect::<Vec<_>>();
            assert!(rows(&two).is_empty(), "the old way has none");
            some += rows(&one).iter().filter(|f| **f == TILES).count();
            others += rows(&one).iter().filter(|f| **f != TILES).count();
            late_ones += usize::from(format!("{:?}", one.stats.late) != format!("{:?}", replica::history::timeline::Stats::default().late));
            assert!(played(&one) == played(&two), "seed {seed}, minute {start}: plays the same");
            for m in &two.transitions {
                for from in [m.at - 1, m.at, m.at + 1] {
                    if from < *start || from > end {
                        continue;
                    }
                    let one = Timeline::read(header, body, hash, from, end).expect("from its middle");
                    let two = Timeline::read(header, other, their, from, end).expect("from its middle");
                    assert!(played(&one) == played(&two), "seed {seed}, minute {start}, from {from}");
                    compared += 1;
                }
            }
            stale += one.transitions.len();
            if let Some(out) = &out {
                for (tag, t) in [("new", &one), ("old", &two)] {
                    let bytes = encode(&t.to_value()).expect("bytes");
                    std::fs::write(out.join(format!("{name}-{seed}-{i:02}-{tag}.cbor")), bytes).expect("written");
                }
            }
        }
        if let Some(out) = &out {
            let up = |r: &Value| match r {
                Value::Array(r) => match &r[2] {
                    Value::Bytes(b) => format!("\"{},{}\":{}", number(&r[0]), number(&r[1]), i32::from_le_bytes(b[..4].try_into().unwrap())),
                    _ => panic!("heights"),
                },
                _ => panic!("a row"),
            };
            let one = |d: &Done| format!("[{},{{{}}}]", d.at, d.rows.iter().map(up).collect::<Vec<_>>().join(","));
            let all = t.done.iter().map(one).collect::<Vec<_>>().join(",");
            std::fs::write(out.join(format!("{name}-{seed}.json")), format!("[{all}]")).expect("written");
        }
    }
    println!("RD {name}: {moments} moments sought are right in both; {stale} moments played, {some} told by the ground's rows, {others} by another field's; {compared} plays from the middle the same; {late_ones} minutes with late records");
    assert!(some > 20, "it was tried at all");
}

#[test]
fn both_forms_say_the_same_of_any_change() {
    both("any", 1..61, false);
}

#[test]
fn both_forms_say_the_same_where_records_are_late() {
    both("late", 1..41, true);
}

#[test]
fn an_end_at_any_write_and_a_start_by_either_build() {
    let t = Tale::new("ends", 7, 18, false, true);
    // What each build leaves that was never ended.
    let whole = |old: bool| {
        let s = Memory::default();
        t.run(&s, old, usize::MAX, 3).0.expect("runs");
        (minutes(&s), s.list(PREFIX).expect("lists").len())
    };
    let whole = [whole(false), whole(true)];
    assert!(whole[0].0 != whole[1].0, "the two write otherwise");
    let mut told = Vec::new();
    for (a, b, c) in (0..8).map(|n| (n & 1 > 0, n & 2 > 0, n & 4 > 0)) {
        let (mut ends, mut right, mut none, mut left_over) = (0, 0, 0, 0);
        for k in 0.. {
            let s = Memory::default();
            t.run(&s, a, usize::MAX, 3).0.expect("runs");
            let done = t.run(&s, b, k, 3).0.is_ok();
            let what = format!("old way {a}, then {b} ended at write {k}");
            minutes(&s);
            let (r, n) = t.sought(&s, &what);
            (right, none) = (right + r, none + n);
            t.run(&s, c, usize::MAX, 3).0.unwrap_or_else(|e| panic!("{what}, then {c}: {} {}", e.name, e.detail));
            let (w, n) = &whole[usize::from(c)];
            assert!(minutes(&s) == *w, "{what}, then {c}: the minutes of a world never ended");
            assert_eq!(t.sought(&s, &what).1, 0, "{what}, then {c}: every moment");
            left_over = left_over.max(s.list(PREFIX).expect("lists").len().saturating_sub(*n));
            ends += 1;
            if done {
                break;
            }
        }
        told.push(format!("({a},{b},{c}): {ends} ends, right at once {right}, not there yet {none}, objects over {left_over}"));
    }
    // And a first run ended.
    for (a, b) in [(false, false), (false, true), (true, false)] {
        let mut ends = 0;
        for k in 0.. {
            let s = Memory::default();
            let done = t.run(&s, a, k, 3).0.is_ok();
            minutes(&s);
            t.sought(&s, "a first run ended");
            t.run(&s, b, usize::MAX, 3).0.unwrap_or_else(|e| panic!("first {a} ended at {k}, then {b}: {} {}", e.name, e.detail));
            assert!(minutes(&s) == whole[usize::from(b)].0, "first {a} ended at {k}, then {b}");
            ends += 1;
            if done {
                break;
            }
        }
        told.push(format!("first {a} then {b}: {ends} ends"));
    }
    for l in told {
        println!("RD ends {l}");
    }
}
