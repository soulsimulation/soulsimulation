//! #10926: a whole audience whose clients are gone at once, as two minutes after a start with nobody back: they stand up
//! over some ticks, and no tick takes long for it.
use super::*;

const BENCHES: usize = 40;

/// Eighty listeners on forty benches of a lecture, all gone in one word of the gateway.
#[test]
#[ignore = "a measurement: release build"]
fn i10926_measure_eighty_gone_at_once() {
    let point = |id: &str, kind: &str, [x, z]: [i64; 2]| {
        format!(
            r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}"}}"#
        )
    };
    let names: Vec<String> = (0..BENCHES).map(|n| format!("bench_{n}")).collect();
    let mut things = vec![point("lecture", "hall-lecture", [0, -98_000])];
    for (n, name) in names.iter().enumerate() {
        let n = i64::try_from(n).unwrap();
        let at = [-10_500 + 3_000 * (n % 8), -104_000 - 3_000 * (n / 8)];
        things.push(point(name, "bench", at));
    }
    let mut ids = vec!["lecture"];
    ids.extend(names.iter().map(String::as_str));
    let l = made(
        "many-away",
        &["hall/lecture.json", "seating/bench.json"],
        &[("hall-lecture", "point"), ("bench", "point")],
        &things,
        &ids,
        "lecture",
        ((0, -90), 2 * BENCHES as u64, 0),
    );
    let (_server, _) = l.serve_in(
        &[],
        &[
            ("WORLDD_TEST_CLOCK", "1"),
            ("WORLDD_GONE_AFTER_MS", "10000"),
        ],
    );
    let mut hands: Vec<Hand> = (l.w.souls.iter())
        .map(|s| Hand::new(&l.socket, &l.w, *s))
        .collect();
    for (k, hand) in hands.iter_mut().enumerate() {
        let (bench, slot) = (l.ids[&names[k / 2]], k as u64 % 2 + 1);
        let seat = Value::Array(vec![
            Value::Bytes(b"seat".to_vec()),
            Value::Array(vec![bench.to_value(), Value::Uint(slot)]),
        ]);
        let takes = BTreeMap::from([(1, Value::Array(vec![seat]))]);
        hand.send("eden:attend", l.bus, takes);
    }
    let mut sit = 0;
    for hand in &mut hands {
        let got = socket_end(&mut hand.s);
        if got.kind != 1 {
            println!("MANY not seated: {got:?}");
        }
        sit += usize::from(got.kind == 1);
    }
    let bodies: Vec<Id> = l.w.souls.iter().map(|s| body_of(&l.w, *s)).collect();
    let seated = || {
        let (copy, _) = served_copy(&l.w);
        let t = copy.tree();
        let of = |b: &&Id| t.node(t.handle(**b).unwrap()).unwrap().parent() != Some(l.w.ground);
        bodies.iter().filter(of).count()
    };
    println!("MANY {sit} seated, {} by the world", seated());
    assert_eq!(seated(), sit);
    let mut gate = wheel::Gate(connect_socket(&l.socket));
    gate.says(&l, &[], true);
    pass(&l.w, Duration::from_secs(5));
    gate.says(&l, &l.w.souls, false);
    let clock = clock_of(&l.w.dir).unwrap();
    let mut took = Vec::new();
    for _ in 0..500 {
        let from = Instant::now();
        clock.lock().unwrap().run(1);
        took.push(from.elapsed().as_micros());
    }
    let mut slow: Vec<(u128, usize)> = took.iter().copied().zip(1..).collect();
    slow.sort_unstable_by(|a, b| b.cmp(a));
    let before = &took[..150];
    println!(
        "MANY µs a tick: {} on average before they are gone; the slowest of all, each with its tick: {:?}",
        before.iter().sum::<u128>() / before.len() as u128,
        &slow[..12]
    );
    println!("MANY µs from tick 185: {:?}", &took[184..260]);
    assert_eq!(seated(), 0, "all stand");
}
