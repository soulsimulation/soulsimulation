
/// Trial only: what each step of an edit's and an undo's commit costs on a ground of 4 km (3969 tiles of 22 KB).
#[test]
#[ignore = "a measure"]
fn n6_cost_of_a_land_edit_at_4_km() {
    use std::time::Instant;
    const ROWS: u64 = 90;
    let (mut w, cr) = world_of(true);
    let tile = |x: i64, z: i64, b: u8| {
        let int = |n: i64| if n < 0 { Value::Nint(n.unsigned_abs() - 1) } else { Value::Uint(n as u64) };
        let mut h: Vec<u8> = (0..65 * 65_i32).flat_map(|i| ((i % 65) * 13 + (i / 65) * 7 + x as i32 * 64).to_le_bytes()).collect();
        h[2000] = b;
        Value::Array(vec![int(x), int(z), Value::Bytes(h), Value::Bytes(vec![b; 4096])])
    };
    let whole = Value::Array((-31..32).flat_map(|z| (-31..32).map(move |x| (x, z))).map(|(x, z)| tile(x, z, 1)).collect());
    // Laid by the world, in parts under a record's limit is not needed here: written straight.
    let t = Instant::now();
    let Value::Array(rows) = whole else { unreachable!() };
    let mut laid = 0;
    for part in rows.chunks(1200) {
        laid += part.len() as u64;
        let change = if laid == part.len() as u64 {
            Change::Set { node: cr, field: ROWS, to: Value::Array(part.to_vec()), by: None }
        } else {
            Change::Rows { node: cr, field: ROWS, rows: part.to_vec(), len: Some(laid) }
        };
        w.foreign(cr, change);
        w.at += 50_000;
    }
    println!("laid in {:?}", t.elapsed());
    let t = Instant::now();
    w.live.tree_for_seal().state_hashes().unwrap();
    println!("first state hash {:?}", t.elapsed());
    for round in 0..3u8 {
        let rows: Vec<Value> = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| tile(x, z, 10 + round)).to_vec();
        let change = Change::Rows { node: cr, field: ROWS, rows, len: None };
        let clock = |what: &str, t: Instant| println!("round {round}: {what} {:?}", t.elapsed());
        let t = Instant::now();
        let before = Before::of(w.live.tree(), [cr]);
        clock("Before::of", t);
        let t = Instant::now();
        let part = w.foreign(cr, change);
        clock("the write", t);
        let unset_states = States::default();
        let t = Instant::now();
        let unset = Unset::on(w.live.tree(), &unset_states);
        let a = settled(&unset, cr);
        clock("settled, before a save", t);
        let t = Instant::now();
        let inv = inverse(&before, &unset, &part).unwrap();
        clock("inverse", t);
        println!("round {round}: {} writes", inv.len());
        let t = Instant::now();
        w.live.tree_for_seal().state_hashes().unwrap();
        clock("the state hash", t);
        let t = Instant::now();
        let unset = Unset::on(w.live.tree(), &unset_states);
        let b = settled(&unset, cr);
        clock("settled, after a save", t);
        assert_eq!(a, b);
        let t = Instant::now();
        let when = When { at: w.at, actor: w.creator() };
        w.history.record(&before, &w.live, &part, None, when);
        clock("History::record", t);
        let t = Instant::now();
        let list = w.history.preview(false, &w.live, &w.world, w.creator(), w.at).unwrap();
        clock("preview (the undo's intake)", t);
        println!("round {round}: {} effects", list.len());
        let t = Instant::now();
        drop(before);
        clock("letting go of the ground as it was", t);
        let t = Instant::now();
        w.undo(&mut ok()).expect("undone");
        clock("undo", t);
        let t = Instant::now();
        w.live.tree_for_seal().state_hashes().unwrap();
        clock("the state hash", t);
    }
    // A wide edit: one tile in every block, 256 of them.
    for round in 0..3u8 {
        let rows: Vec<Value> = (-31..32).step_by(4).flat_map(|z: i64| (-31..32).step_by(4).map(move |x: i64| (x, z))).map(|(x, z)| tile(x, z, 20 + round)).collect();
        println!("wide {round}: {} tiles", rows.len());
        let clock = |what: &str, t: Instant| println!("wide {round}: {what} {:?}", t.elapsed());
        let before = Before::of(w.live.tree(), [cr]);
        let t = Instant::now();
        let part = w.foreign(cr, Change::Rows { node: cr, field: ROWS, rows, len: None });
        clock("the write", t);
        let t = Instant::now();
        w.history.record(&before, &w.live, &part, None, When { at: w.at, actor: w.creator() });
        clock("History::record", t);
        let t = Instant::now();
        w.live.tree_for_seal().state_hashes().unwrap();
        clock("the state hash", t);
        drop(before);
        let t = Instant::now();
        w.history.preview(false, &w.live, &w.world, w.creator(), w.at).unwrap();
        clock("preview (the undo's intake)", t);
        let t = Instant::now();
        w.undo(&mut ok()).expect("undone");
        clock("undo", t);
        let t = Instant::now();
        w.live.tree_for_seal().state_hashes().unwrap();
        clock("the state hash", t);
    }
}
