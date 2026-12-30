//! #12053: a Soul that dances with another asks for a seat, and the dance's next move takes its body back. The refusal
//! keeps its name and says what the Soul is still in and the leave that frees it. Once its partner has left, the dance is
//! over for it too, and the seat is its own at the first try. A seat somebody else has is refused as before.
use super::*;

/// Two dance on the beat, begun by an offer. (The test world's own name for an activity of two is `pair`.)
fn dance() -> ActivityKind {
    let mut k = activity(PAIR, ["test:one", "test:other"]);
    k.beat = true;
    for r in &mut k.roles {
        r.claims = vec![replica::bodies::Want::All(Class::Locomotion)];
        r.mv = Some(name("souls:dance"));
    }
    k
}

#[test]
fn i12053_who_is_still_in_a_dance_is_told_so_and_the_last_one_is_free() {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    cfg.engine = Some((tree_rules(), vec![dance()]));
    let store = Mem::with(Vec::new());
    let (run, mut a, mut b) = serve_world("i12053", world(), entries(), cfg, store);
    let offered = a.act(
        "activity:offer",
        Some(ground()),
        p(&[
            (1, Value::Text(name(&fullname(PAIR)))),
            (2, Value::Text(name("test:one"))),
            (3, Value::Array(vec![w2().to_value()])),
        ]),
    );
    let dance = run.created(&offered.expect("offered"), PAIR);
    b.act("activity:accept", Some(dance), BTreeMap::new())
        .expect("accepted");
    std::thread::sleep(Duration::from_millis(2_500));

    let sat = b.act("test:sit", Some(sofa()), BTreeMap::new());
    let words = b.detail().unwrap_or_default();
    println!("#12053 still dancing: {sat:?}: {words}");
    assert_eq!(sat, Err("claim-taken".to_owned()), "{words}");
    let id = replica::world_model::show(dance);
    assert!(words.contains("you are still in pair,"), "{words}");
    assert!(
        words.contains(&format!("next: leave {id} first")),
        "{words}"
    );

    a.act("activity:leave", Some(dance), BTreeMap::new())
        .expect("the partner leaves");
    std::thread::sleep(Duration::from_millis(600));
    let seat = || {
        let named = [&b"seat"[..], b"seat_1"].map(|t| Value::Bytes(t.to_vec()));
        p(&[(1, Value::Array(vec![Value::Array(named.to_vec())]))])
    };
    b.act("test:sit", Some(sofa()), seat())
        .expect("the last one is free: the seat at the first try");

    let sat = a.act("test:sit", Some(sofa()), seat());
    let words = a.detail().unwrap_or_default();
    println!("#12053 a seat somebody has: {sat:?}: {words}");
    assert!(sat.is_err() && !words.contains("still in"), "{words}");
    run.stop();
}
