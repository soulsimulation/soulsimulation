
/// With 300 older edits in the list an undo takes as long as with none.
#[test]
fn i10401_trial_an_undo_with_three_hundred_older_edits() {
    let y = Yard::new("i10401-many");
    let candle = y.place("eden:candle", OTHER);
    let thing = y.place("eden:candle", FIRST);
    let paint = |k: u64| {
        let part = Value::Text(Name::new(replica::tint::WHOLE).unwrap());
        Op::Set {
            node: Ref::Node(candle),
            field: replica::tint::F_TINT,
            to: Value::Array(vec![Value::Array(vec![part, Value::Uint(k + 1)])]),
        }
    };
    let time = |older: usize| {
        let mut took = Vec::new();
        for k in 0..8 {
            let (node, at) = (Ref::Node(thing), y.spot([THERE[0], THERE[1] + 200 * k]));
            y.edit(Op::Move { node, at });
            let from = std::time::Instant::now();
            let got = y.undo();
            took.push(from.elapsed().as_micros());
            assert_eq!(got.kind, 1, "{got:?}");
        }
        took.sort_unstable();
        println!("MANY {older} older: an undo takes {took:?} us, the middle {} us", took[4]);
    };
    time(0);
    let from = std::time::Instant::now();
    for k in 0..300 {
        y.edit(paint(k));
    }
    println!("MANY 300 edits in {} ms", from.elapsed().as_millis());
    time(300);
    let from = std::time::Instant::now();
    for _ in 0..300 {
        let got = y.undo();
        assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    }
    println!("MANY 300 undos in {} ms", from.elapsed().as_millis());
    time(0);
}
