use super::*;

fn id(n: u64) -> Id {
    Id::new(crate::ids::Scope([0x5b; 16]), n).unwrap()
}
fn row(k: u64, b: u8) -> Value {
    Value::Array(vec![
        Value::Uint(k),
        Value::Uint(0),
        Value::Bytes(vec![b; 1024]),
    ])
}
fn tiles(b: &[u8]) -> Value {
    Value::Array((0..b.len() as u64).map(|k| row(k, b[k as usize])).collect())
}
/// A projection's nodes: each `[id, {1: kind, 5: fields}]`, in id order; the rest of its keys as a reader has them.
fn projection(nodes: Vec<(u64, BTreeMap<u64, Value>)>) -> Value {
    let mut m: BTreeMap<u64, Value> = [3, 4, 6, 8, 9]
        .into_iter()
        .map(|k| (k, Value::Array(Vec::new())))
        .collect();
    m.insert(1, Value::Uint(9));
    m.insert(7, Value::Array(Vec::new()));
    m.insert(
        2,
        Value::Array(
            nodes
                .into_iter()
                .map(|(n, f)| {
                    Value::Array(vec![
                        id(n).to_value(),
                        Value::Map(BTreeMap::from([
                            (1, Value::Text(Name::new("t:ground").unwrap())),
                            (NODE_FIELDS, Value::Map(f)),
                        ])),
                    ])
                })
                .collect(),
        ),
    );
    Value::Map(m)
}

/// #8380: a node row changed only in some rows of one field goes in a delta as those rows, and a reader puts the
/// whole row back from its state: the delta it plays is the one worked out whole. A row changed in more than that,
/// or whose rows are not under half its field, stays whole.
#[test]
fn a_node_changed_in_some_rows_of_a_field_goes_as_those_rows_and_reads_back_whole() {
    let ground = |b: &[u8], n: u64| BTreeMap::from([(25, tiles(b)), (7, Value::Uint(n))]);
    // Rows too small for a cells row to be smaller: written whole in either setting.
    let little = |b: &[u8]| {
        let rows = b.iter().zip(0..).map(|(b, k)| {
            Value::Array(vec![
                Value::Uint(k),
                Value::Uint(0),
                Value::Bytes(vec![*b; 4]),
            ])
        });
        BTreeMap::from([(25, Value::Array(rows.collect())), (7, Value::Uint(0))])
    };
    let mut changed = [1u8; 32];
    changed[4] = 2;
    changed[20] = 3;
    let before = projection(vec![
        (1, ground(&[1; 32], 0)),
        (2, ground(&[1; 32], 0)),
        (3, ground(&[1; 2], 0)),
        (4, little(&[1; 2])),
    ]);
    let after = projection(vec![
        (1, ground(&changed, 0)),
        (2, ground(&changed, 1)),
        (3, ground(&[1, 2], 0)),
        (4, little(&[1, 2])),
    ]);
    let delta = context_delta(&before, &after).unwrap();
    let small = compacted(&before, delta.clone()).unwrap();
    let m = map(&small).unwrap();
    // The two rows whole, or as their changed cells where this run writes cells rows
    // (`crate::edit::cells::writing`, off unless a run turns it on by name).
    // Node 3's one row is half its field whole, and far under half of it as its cells.
    let writing = crate::edit::cells::writing();
    let sent = |n: u64, rows: Vec<Value>| {
        Value::Array(vec![id(n).to_value(), Value::Uint(25), Value::Array(rows)])
    };
    let moved = if writing {
        let cells = |was: &[u8], now: &[u8]| {
            let c = crate::edit::changed_rows_as(&tiles(was), &tiles(now), true).unwrap();
            assert!(c.iter().all(crate::edit::cells::in_place));
            c
        };
        let two = cells(&[1; 32], &changed);
        assert_eq!(two.len(), 2);
        vec![sent(1, two), sent(3, cells(&[1; 2], &[1, 2]))]
    } else {
        vec![sent(1, vec![row(4, 2), row(20, 3)])]
    };
    assert_eq!(
        m[&FIELD_ROWS],
        Value::Array(moved),
        "node 1 as its two rows, and node 3 as its one where that is its cells"
    );
    let whole: Vec<Id> = arr(&m[&2])
        .unwrap()
        .iter()
        .map(|r| read_id(&arr(r).unwrap()[0]).unwrap())
        .collect();
    assert_eq!(
        whole,
        if writing {
            vec![id(2), id(4)]
        } else {
            vec![id(2), id(3), id(4)]
        },
        "node 2 changed in another field too; node 4's one row, and node 3's whole, is half its field: each whole"
    );
    assert!(encoded(&small).unwrap().len() + (28 << 10) < encoded(&delta).unwrap().len());
    assert_eq!(expanded(&before, &small).unwrap(), delta, "read back whole");
    assert_eq!(
        apply_observation_unchecked(&before, &expanded(&before, &small).unwrap()),
        after
    );
    // Rows of a node the state does not hold, or that replace no row, are refused, never guessed at.
    let stray = Value::Map(BTreeMap::from([(
        FIELD_ROWS,
        Value::Array(vec![Value::Array(vec![
            id(9).to_value(),
            Value::Uint(25),
            Value::Array(vec![row(4, 2)]),
        ])]),
    )]));
    assert!(expanded(&before, &stray).is_err());
    let none = Value::Map(BTreeMap::from([(
        FIELD_ROWS,
        Value::Array(vec![Value::Array(vec![
            id(1).to_value(),
            Value::Uint(25),
            Value::Array(vec![row(99, 2)]),
        ])]),
    )]));
    assert!(expanded(&before, &none).is_err());
}

/// #8380: field rows that hold cells rows read back whole on the state they were made on, and are refused on any
/// other: an amount is never added to bytes it was not made on, nor a second time.
#[test]
fn a_cells_delta_played_on_another_state_is_refused_and_never_applied() {
    let ground = |b: &[u8]| BTreeMap::from([(25, tiles(b)), (7, Value::Uint(0))]);
    let mut changed = [1u8; 32];
    changed[4] = 2;
    changed[20] = 3;
    let before = projection(vec![(1, ground(&[1; 32]))]);
    let after = projection(vec![(1, ground(&changed))]);
    let cells = crate::edit::changed_rows_as(&tiles(&[1; 32]), &tiles(&changed), true).unwrap();
    assert!(cells.iter().all(crate::edit::cells::in_place));
    let whole = context_delta(&before, &after).unwrap();
    let Value::Map(mut small) = whole.clone() else {
        panic!("a delta is a map")
    };
    small.insert(2, Value::Array(Vec::new()));
    small.insert(
        FIELD_ROWS,
        Value::Array(vec![Value::Array(vec![
            id(1).to_value(),
            Value::Uint(25),
            Value::Array(cells),
        ])]),
    );
    let small = Value::Map(small);
    assert_eq!(expanded(&before, &small).unwrap(), whole, "read back whole");
    // Another state: one of the two rows holds other bytes. The state after the delta: a second time.
    let mut other = [1u8; 32];
    other[20] = 9;
    for (what, state) in [
        ("another state", projection(vec![(1, ground(&other))])),
        ("a second time", after.clone()),
    ] {
        let kept = state.clone();
        assert!(expanded(&state, &small).is_err(), "{what}");
        assert_eq!(state, kept, "{what}: the state is as it was");
    }
}

/// The keyed rows of `delta` merged into `before`, as a whole cut's reader merges them, unvalidated.
fn apply_observation_unchecked(before: &Value, delta: &Value) -> Value {
    let mut next = map(before).unwrap().clone();
    for (k, v) in map(delta).unwrap() {
        let value = if KEYED.contains(k) {
            merged(&next[k], v).unwrap()
        } else {
            v.clone()
        };
        next.insert(*k, value);
    }
    Value::Map(next)
}
