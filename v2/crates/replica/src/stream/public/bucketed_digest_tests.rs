use super::*;
use crate::effects::{FIXTURE_HEADER, fixture_bytes};

/// splitmix64: the test's own random numbers, the same on every machine.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn id(scope: u8, n: u64) -> Id {
    Id::new(crate::ids::Scope([scope; 16]), n).unwrap()
}
fn row_value(r: &mut Rng) -> Value {
    let mut m = BTreeMap::from([(1, Value::Uint(r.below(1000)))]);
    if r.below(2) == 0 {
        m.insert(
            2,
            Value::Bytes((0..r.below(40)).map(|_| r.below(256) as u8).collect()),
        );
    }
    Value::Map(m)
}

/// A projection held as a plain model, field by field, rows by id: what the digest is worked out from whole.
fn whole_value(next: u64, time: &Value, rows: &BTreeMap<u64, BTreeMap<Id, Value>>) -> Value {
    let mut m = BTreeMap::from([(1, Value::Uint(next)), (7, time.clone())]);
    for k in KEYED {
        m.insert(k, paired(rows[&k].clone()));
    }
    Value::Map(m)
}

/// Random edits to a kept projection (rows made, changed and taken out in every keyed field, field 1 and field 7
/// changed, ids from several scopes, some edits that change nothing), committed one by one or several together:
/// after each commit the kept digest is the one worked out from the whole projection, from a model kept apart
/// from it. The number of mismatches seen.
fn random_edits(seed: u64, steps: usize) -> usize {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let state = State::start(header.zone, header.kinds[0].clone());
    let mut r = Rng(seed);
    let mut rows: BTreeMap<u64, BTreeMap<Id, Value>> =
        KEYED.iter().map(|k| (*k, BTreeMap::new())).collect();
    for _ in 0..300 {
        let k = KEYED[r.below(6) as usize];
        rows.get_mut(&k)
            .unwrap()
            .insert(id(r.below(3) as u8, r.below(2000)), row_value(&mut r));
    }
    let (mut next, mut time) = (1, Value::Array(Vec::new()));
    let mut p = Projection::new(&header, &state, whole_value(next, &time, &rows)).unwrap();
    let mut wrong = 0;
    for _ in 0..steps {
        for _ in 0..=r.below(3) {
            let k = KEYED[r.below(6) as usize];
            let field = rows.get_mut(&k).unwrap();
            match r.below(4) {
                0 | 1 => {
                    field.insert(id(r.below(3) as u8, r.below(2000)), row_value(&mut r));
                }
                2 => {
                    if let Some(i) = field
                        .keys()
                        .nth(r.below(field.len().max(1) as u64) as usize)
                    {
                        let i = *i;
                        field.remove(&i);
                    }
                }
                _ => {
                    // Written again as it is: nothing changes.
                }
            }
        }
        if r.below(4) == 0 {
            next += 1;
        }
        if r.below(8) == 0 {
            time = Value::Array(vec![Value::Uint(r.below(100))]);
        }
        let whole = whole_value(next, &time, &rows);
        let told = p.whole(&header, &state, whole.clone()).unwrap();
        p.commit(told);
        if p.digest() != digest(&whole).unwrap() {
            wrong += 1;
        }
        assert_eq!(p.value().unwrap(), whole, "seed {seed}: the kept rows");
    }
    wrong
}

/// The property (#8923): the digest kept bucket by bucket equals the one worked out whole, after random edits.
#[test]
fn kept_digest_is_the_whole_digest_after_random_edits() {
    for seed in 1..=12 {
        assert_eq!(random_edits(seed, 120), 0, "seed {seed}");
    }
}

/// Negative control: a projection that never forgets a changed bucket's hash is caught by the same property.
#[test]
fn a_stale_bucket_hash_is_caught() {
    stale::set(true);
    let wrong: usize = (1..=4).map(|seed| random_edits(seed, 50)).sum();
    stale::set(false);
    assert!(wrong > 0, "a stale bucket hash went unseen");
}

fn small() -> Value {
    let rows: BTreeMap<u64, BTreeMap<Id, Value>> = KEYED
        .iter()
        .map(|k| {
            (
                *k,
                (1..=40)
                    .map(|n| (id(7, n * 3 + k), Value::Uint(n)))
                    .collect(),
            )
        })
        .collect();
    whole_value(9, &Value::Array(Vec::new()), &rows)
}
fn with(v: &Value, k: u64, f: impl FnOnce(&mut Vec<Value>)) -> Value {
    let mut m = map(v).unwrap().clone();
    let Some(Value::Array(rows)) = m.get_mut(&k) else {
        unreachable!()
    };
    f(rows);
    Value::Map(m)
}

/// The rows a reader keeps hash again only the buckets a change touches, and give the digest of the whole.
#[test]
fn kept_rows_hash_again_only_the_buckets_a_change_touches() {
    let v = small();
    let of = |w: &Value, kept: &KeptRows| {
        let m = map(w).unwrap();
        kept.digest(&m[&1], &m[&7]).unwrap()
    };
    let mut kept = KeptRows::of(&v).unwrap().expect("rows in id order");
    assert_eq!(of(&v, &kept), digest(&v).unwrap());
    // In field 2: its first row changed, its second gone, one made after the last.
    let (changed, gone, made) = (id(7, 5), id(7, 8), id(9, 1));
    let delta = BTreeMap::from([(
        2,
        Value::Array(vec![
            pair(changed, Value::Uint(999)),
            Value::Array(vec![gone.to_value()]),
            pair(made, Value::Uint(1)),
        ]),
    )]);
    kept.take(&delta).unwrap();
    let again: Vec<BTreeSet<usize>> = kept
        .0
        .iter()
        .map(|f| {
            let hashes = f.hashes.borrow();
            (0..BUCKETS).filter(|i| hashes[*i].is_none()).collect()
        })
        .collect();
    assert_eq!(again[0], BTreeSet::from([changed, gone, made].map(bucket)));
    assert!(again[1..].iter().all(BTreeSet::is_empty));
    let w = with(&v, 2, |rows| {
        rows[0] = pair(changed, Value::Uint(999));
        rows.remove(1);
        rows.push(pair(made, Value::Uint(1)));
    });
    assert_eq!(of(&w, &kept), digest(&w).unwrap());
    for k in KEYED {
        let out = with(&v, k, |rows| rows.swap(0, 1));
        assert!(KeptRows::of(&out).unwrap().is_none(), "field {k}");
    }
}

/// A reader whose kept hash is stale refuses the change, stays where it was, and then takes the change from its
/// state; a state that is not what its changes led to is caught by the check of the whole.
#[test]
fn a_reader_catches_a_stale_hash_and_a_state_its_changes_did_not_lead_to() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let state = State::start(header.zone, header.kinds[0].clone());
    let at = |n: u64| {
        let mut m = map(&project(&header, &state).unwrap()).unwrap().clone();
        let Some(Value::Array(rows)) = m.get_mut(&2) else {
            unreachable!()
        };
        let mut root = map(&arr(&rows[0]).unwrap()[1]).unwrap().clone();
        root.insert(5, Value::Map(BTreeMap::from([(42, Value::Uint(n))])));
        rows[0] = pair(header.zone, Value::Map(root));
        m.insert(1, Value::Uint(n));
        Value::Map(m)
    };
    let states: Vec<Value> = (0..4).map(at).collect();
    let mut reader = ProjectionReader::new(&header, states[0].clone()).unwrap();
    let step = |reader: &mut ProjectionReader, n: usize| {
        let (old, new) = (&states[n - 1], &states[n]);
        let delta = observation_delta(&header, old, new).unwrap();
        let (before, after) = (digest(old).unwrap(), digest(new).unwrap());
        reader.apply(&delta, &before, &after, n as u64 - 1)
    };
    step(&mut reader, 1).unwrap();
    stale::set(true);
    let refused = step(&mut reader, 2);
    stale::set(false);
    assert_eq!(
        refused.unwrap_err().detail,
        "history observation result digest"
    );
    assert_eq!(reader.state(), &states[1]);
    for (n, now) in states.iter().enumerate().skip(2) {
        step(&mut reader, n).unwrap();
        assert_eq!(reader.state(), now);
        reader.whole().unwrap();
    }
    reader.state = states[2].clone();
    assert_eq!(
        reader.whole().unwrap_err().detail,
        "history observation result digest"
    );
}

/// #8967: a projection whose keyed rows are out of id order never has the digest of the same rows in id order,
/// whether the two rows swapped lie in different buckets (which the buckets alone did not tell apart) or in one,
/// or an id is there twice; each order has its own digest, and the whole and the streamed digest agree.
#[test]
fn rows_out_of_id_order_never_have_the_ordered_digest() {
    let v = small();
    let streamed = |w: &Value| {
        let enc: Vec<Vec<u8>> = arr(field(map(w).unwrap(), 2).unwrap())
            .unwrap()
            .iter()
            .map(|r| encoded(r).unwrap())
            .collect();
        streamed_digest(w, &enc, None).unwrap()
    };
    let d = digest(&v).unwrap();
    assert_eq!(streamed(&v), d, "in id order: the same digest");
    let mut seen = BTreeSet::from([d]);
    for k in KEYED {
        let ids: Vec<Id> = arr(field(map(&v).unwrap(), k).unwrap())
            .unwrap()
            .iter()
            .map(|r| id_value(r).unwrap().0)
            .collect();
        let apart = (1..ids.len())
            .find(|j| bucket(ids[0]) != bucket(ids[*j]))
            .expect("two rows in different buckets");
        let together = (1..ids.len()).find(|j| bucket(ids[0]) == bucket(ids[*j]));
        let mut cases = vec![(
            with(&v, k, |rows| rows.swap(0, apart)),
            "two rows in different buckets swapped",
        )];
        if let Some(j) = together {
            cases.push((
                with(&v, k, |rows| rows.swap(0, j)),
                "two rows in one bucket swapped",
            ));
        }
        cases.push((
            with(&v, k, |rows| rows.swap(apart, apart + 1)),
            "two neighbours swapped",
        ));
        cases.push((
            with(&v, k, |rows| {
                let first = rows[0].clone();
                rows.insert(1, first);
            }),
            "an id twice",
        ));
        for (w, what) in cases {
            let got = digest(&w).unwrap();
            assert_eq!(streamed(&w), got, "field {k}, {what}: whole and streamed");
            assert!(seen.insert(got), "field {k}, {what}: a digest of its own");
        }
    }
}

/// The same world gives the same digest; a changed row, a row more or less, a row's id, field 1 or field 7
/// changes it; so does the same row in another keyed field.
#[test]
fn a_changed_row_changes_the_digest_and_the_same_world_keeps_it() {
    let v = small();
    let d = digest(&v).unwrap();
    assert_eq!(digest(&v.clone()).unwrap(), d, "the same world");
    let mut seen = BTreeSet::from([d.clone()]);
    let mut differs = |w: Value, what: &str| {
        assert!(
            seen.insert(digest(&w).unwrap()),
            "{what} changes the digest"
        );
    };
    for k in KEYED {
        differs(
            with(&v, k, |r| {
                r[5] = pair(id_value(&r[5]).unwrap().0, Value::Uint(999))
            }),
            &format!("a changed row in field {k}"),
        );
        differs(
            with(&v, k, |r| {
                r.remove(7);
            }),
            &format!("a row gone from field {k}"),
        );
        differs(
            with(&v, k, |r| r.push(pair(id(9, 1), Value::Uint(1)))),
            &format!("a row made in field {k}"),
        );
    }
    differs(
        with(&v, 2, |r| r[3] = pair(id(8, 3), Value::Uint(4))),
        "a row's id",
    );
    let mut m = map(&v).unwrap().clone();
    m.insert(1, Value::Uint(10));
    differs(Value::Map(m), "field 1");
    let mut m = map(&v).unwrap().clone();
    m.insert(7, Value::Array(vec![Value::Uint(1)]));
    differs(Value::Map(m), "field 7");
    // Field 3's rows moved to field 9 whole, with nothing else changed.
    let mut m = map(&v).unwrap().clone();
    let three = m.insert(3, Value::Array(Vec::new())).unwrap();
    m.insert(9, three);
    differs(Value::Map(m), "rows moved to another field");
    // Not a projection: no digest.
    let mut m = map(&v).unwrap().clone();
    m.remove(&4);
    assert_eq!(
        digest(&Value::Map(m)).unwrap_err().detail,
        "public projection fields"
    );
}

/// Ids made one after another spread over the buckets.
#[test]
fn ids_in_a_row_spread_over_the_buckets() {
    let mut counts = vec![0usize; BUCKETS];
    for n in 0..25_600 {
        counts[bucket(id(1, n))] += 1;
    }
    let (least, most) = (counts.iter().min().unwrap(), counts.iter().max().unwrap());
    assert!(*least >= 50 && *most <= 160, "{least}..{most}");
}

/// A generation of an older format keeps the whole-projection digest; this one's is the bucketed one.
#[test]
fn the_digest_follows_the_generation_s_format() {
    let v = small();
    assert_eq!(digest_in(Some(FORMAT), &v).unwrap(), digest(&v).unwrap());
    for f in [PLAIN_FORMAT, PACKED_FORMAT] {
        assert_eq!(
            digest_in(Some(f), &v).unwrap(),
            sha256(&encoded(&v).unwrap()).to_vec()
        );
    }
    assert_ne!(digest(&v).unwrap(), whole_digest(&v).unwrap());
}
