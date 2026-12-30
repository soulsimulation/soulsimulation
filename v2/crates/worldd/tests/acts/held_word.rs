//! #12045: a bare act word whose form needs its thing in the hand goes to what the Soul holds before anything that
//! stands near; a word that takes a thing up passes over what is held already.
//! `cargo test -p worldd --test acts held_word -- --nocapture`.
use super::*;

const COFFEE: &str = "eden:cup_of_coffee";
const ROLL: &str = "eden:bread_roll";
/// The coffee left in a cup, and the bites left of a roll.
const F_LEFT: u64 = 28;

fn mine() -> Id {
    id(12_045)
}
fn others() -> Id {
    id(12_046)
}

/// [`entries`] with the cup and the roll as the content ships them.
fn table_kinds() -> Json {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    for (kind, text) in [
        (
            COFFEE,
            include_str!("../../../../../content/kinds/kitchen/cup_of_coffee.json"),
        ),
        (
            ROLL,
            include_str!("../../../../../content/kinds/food/bread_roll.json"),
        ),
    ] {
        all.retain(|(k, _)| k != kind);
        all.push((kind.into(), parse(text).unwrap()));
    }
    Json::Obj(all)
}

/// A loose thing `node` that goes by the entry `entry`, `dx` µm east of the first walker.
fn loose(node: Id, entry: &str, dx: i64) -> (Id, Change) {
    let at = Vec3::new(at1().x + dx, 0, at1().z);
    let mut made = create(node, CAN, ground(), at);
    if let Change::Create { fields, .. } = &mut made.1 {
        fields.insert(import_eden::F_ENTRY, Value::Text(name(entry)));
    }
    made
}

fn table(tag: &str, entry: &str) -> (Run, Client, Replica) {
    let mut all = built();
    // The vessel's own `sip` needs no hand: with it near, the word would always find something to do.
    all.retain(|(_, c)| !matches!(c, Change::Create { node, .. } if *node == vessel()));
    all.push(loose(mine(), entry, -300_000));
    all.push(loose(others(), entry, -500_000));
    let made = world_of(zone_place(), all);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    let kept = made.frozen();
    let (run, a, _) = serve_world(tag, made, table_kinds(), cfg, Mem::with(Vec::new()));
    (run, a, kept)
}

fn left(r: &Replica, node: Id) -> Option<Value> {
    let tree = r.tree();
    let n = tree.node(tree.handle(node)?)?;
    n.fields().get(&F_LEFT).cloned()
}

/// Takes one of two things that go by `entry` and says `verb` alone: it is done with the one in the hand.
fn used_from_the_hand(tag: &str, entry: &str, verb: &str) {
    let (run, mut a, kept) = table(tag, entry);
    a.act("test:take", Some(mine()), BTreeMap::new())
        .expect("taken");
    let before = run.replay_on(kept.frozen());
    let used = a.act(verb, None, BTreeMap::new());
    println!("#12045 {verb} alone: {used:?} {:?}", a.detail());
    let after = run.replay_on(kept.frozen());
    run.stop();
    used.expect("done with what is in the hand");
    assert_eq!(parent(&after, mine()).0, Some(w1()), "still in the hand");
    let less = |thing| left(&before, thing) != left(&after, thing);
    assert!(less(mine()), "the one in the hand is less");
    assert!(!less(others()), "the other is untouched");
}

/// The cup in the hand is sipped although another full one stands half a metre away. Before, what was held was never
/// tried, and the other's refusal said to take a cup.
#[test]
fn i12045_a_bare_sip_is_from_the_cup_in_the_hand() {
    used_from_the_hand("i12045s", COFFEE, "test:sip");
}

/// The same with a roll and its bite.
#[test]
fn i12045_a_bare_bite_is_of_the_roll_in_the_hand() {
    used_from_the_hand("i12045b", ROLL, "test:bite");
}

/// With a cup in each hand one is sipped. With nothing in the hand the word is refused as before, naming those near.
#[test]
fn i12045_two_in_the_hands_and_none() {
    let (run, mut a, kept) = table("i12045t", COFFEE);
    let none = a.act("test:sip", None, BTreeMap::new());
    let words = a.detail().unwrap_or_default();
    println!("#12045 sip, nothing held: {none:?} {words}");
    for cup in [mine(), others()] {
        a.act("test:take", Some(cup), BTreeMap::new())
            .expect("taken");
    }
    let before = run.replay_on(kept.frozen());
    let used = a.act("test:sip", None, BTreeMap::new());
    println!("#12045 sip, two held: {used:?} {:?}", a.detail());
    let after = run.replay_on(kept.frozen());
    run.stop();
    none.expect_err("nothing in the hand");
    assert!(
        words.contains(" m away)") && !words.contains("in your hand"),
        "{words}"
    );
    used.expect("one of the two");
    let less = [mine(), others()]
        .iter()
        .filter(|c| left(&before, **c) != left(&after, **c))
        .count();
    assert_eq!(less, 1, "one cup, not both");
}

/// A bare `take` with a cup in the hand takes another thing: what is held already is never what it means.
#[test]
fn i12045_a_bare_take_is_not_what_is_held() {
    let (run, mut a, kept) = table("i12045k", COFFEE);
    a.act("test:take", Some(mine()), BTreeMap::new())
        .expect("taken");
    let next = a.act("test:take", None, BTreeMap::new());
    println!("#12045 take alone: {next:?} {:?}", a.detail());
    let after = run.replay_on(kept.frozen());
    run.stop();
    next.expect("another is taken");
    let held = after.children(w1(), None).unwrap_or_default();
    assert_eq!(held.len(), 2, "two in the hands: {held:?}");
}
