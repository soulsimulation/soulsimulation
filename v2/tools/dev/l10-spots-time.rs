
/// Trial only: how long a refusal takes in the public map, with 30 Souls who walked in.
#[test]
fn trial_how_long_a_refusal_takes() {
    let s = Seats::new("trial-spots");
    let _served = s.serve();
    let (copy, _) = served_copy(&s.w);
    let mut souls = Vec::new();
    for (n, id) in s.w.souls.iter().enumerate() {
        let mut soul = Hand::new(&s.socket, &s.w, *id);
        s.goes(&mut soul, [n as i64 % 15 * 3, 1 + n as i64 / 15]);
        souls.push(soul);
    }
    let (t, mut things) = (copy.tree(), 0);
    let mut stack = vec![t.handle(s.w.ground).unwrap()];
    while let Some(h) = stack.pop() {
        things += 1;
        stack.extend(t.children(h).unwrap_or(&[]));
    }
    println!("TIME world: {things} things, {} Souls", souls.len());
    let post = || BTreeMap::from([solid([300, 300], 900)]);
    let named = |n: u64, at| {
        let mut op = s.thing(at, post());
        if let Op::Place { name, .. } = &mut op {
            *name = n;
        }
        op
    };
    s.edit(&[s.thing([10, 5], bench())]);
    s.edit(&[named(1, [20, 5]), named(2, [30, 5])]);
    let rows: [(&str, Vec<Op>); 4] = [
        ("free ground, checked", vec![s.thing([40, 5], bench())]),
        ("a bench on a bench", vec![s.thing([10, 5], bench())]),
        ("a post on a post", vec![named(1, [20, 5])]),
        ("two of one edit, no spot passes", vec![named(1, [20, 5]), named(2, [30, 5])]),
    ];
    for (what, ops) in rows {
        let mut took = Vec::new();
        let mut last = String::new();
        for _ in 0..12 {
            let mut link = connect_socket(&s.socket);
            link.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
            let planned = served_copy(&s.w).0.version();
            let bytes = edit_batch_intent(&s.w, s.author.1, s.seq(), planned, ops.clone());
            let mut i = Intent::read(&bytes).unwrap();
            i.parameters = replica::edit::wire::with_check(i.parameters, true);
            let bytes = encode(&i.to_value()).unwrap();
            let from = Instant::now();
            link.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes()).unwrap();
            link.write_all(&bytes).unwrap();
            let got = socket_end(&mut link);
            took.push(from.elapsed().as_millis());
            last = format!("{} {} {}", got.kind, got.reason, got.detail);
        }
        took.sort_unstable();
        println!("TIME {what}: least {} middle {} most {} ms, of 12; {last}", took[0], took[6], took[11]);
    }
}
