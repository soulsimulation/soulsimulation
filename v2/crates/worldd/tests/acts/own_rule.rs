//! #11558: a world's own rule that is against an act. It is asked once the core has nothing against it, for what a Soul
//! takes and for what it is handed; its words are the refusal's; and a rule that goes wrong is against nothing.
use super::*;
use replica::addons::{Named, Question};
use worldd::addons::{FOLDER, Start, Wishes};

#[path = "../heard_sky/rule_module.rs"]
mod rule_module;
use rule_module::{ANSWERS, LOOPS, module};

/// "One for each": `comes * hands != 0`, the first word of its input and the twelfth.
const ONE_EACH: &[u8] = &[
    0x41, 0, 0x29, 3, 8, 0x41, 0, 0x29, 3, 96, 0x7e, 0x42, 0, 0x52, 0xad,
];

/// A rule's module that runs `body` and has these words to say.
fn says(words: &[u8; 12], body: &[u8]) -> Vec<u8> {
    module(words.map(i64::from), body)
}

/// The test world served, its rule for acts `rule`, kept as `worldd addon` keeps it.
fn ruled(tag: &str, rule: Option<&[u8]>) -> (Run, Client, Client) {
    let dir = std::env::temp_dir().join(format!("act-rule-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
    let mut asked = Wishes::new();
    if let Some(bytes) = rule {
        let module = [vec![0x12, 32], replica::ids::sha256(bytes).to_vec()].concat();
        let file = format!("{}.wasm", replica::encode::to_hex(&module));
        std::fs::write(dir.join(FOLDER).join(file), bytes).unwrap();
        let name = name("one_each");
        asked.insert(Question::Act, Some(Named { name, module }));
    }
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(PAIR, ["test:first", "test:second"])],
    ));
    cfg.addons = Some(Start { dir, asked });
    serve_world(tag, world(), entries(), cfg, Mem::with(Vec::new()))
}

const SAID: &str = "this world's own rule one_each says no: \"one for each\"; next: choose another act, or ask again later";

fn item(thing: Id) -> BTreeMap<u64, Value> {
    p(&[(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"item".to_vec()),
            thing.to_value(),
        ])]),
    )])
}

/// `a` offers `thing`, which it holds, to the other: the offer.
fn offers(run: &Run, a: &mut Client, thing: Id) -> Id {
    let give = p(&[
        (1, Value::Text(name(&fullname(PAIR)))),
        (2, Value::Text(name("test:first"))),
        (3, Value::Array(vec![w2().to_value()])),
        (4, thing.to_value()),
    ]);
    let give = a
        .act("activity:offer", Some(ground()), give)
        .expect("offered");
    super::held_by_another::offered(run, &give, thing)
}

#[test]
fn i11558_one_each_for_what_a_soul_takes_and_for_what_it_is_handed() {
    let (run, mut a, mut b) = ruled("i11558", Some(&says(b"one for each", ONE_EACH)));
    let none = BTreeMap::new;
    let holds = |thing: Id| parent(&run.replay(), thing).0;
    a.act("test:take", Some(vessel()), none())
        .expect("with free hands");
    let second = a.act("test:take", Some(near_can()), none());
    println!("#11558 a second: {second:?} {:?}", a.detail());
    assert_eq!(second, Err("rule-said-no".to_owned()));
    assert_eq!(a.detail().as_deref(), Some(SAID));
    assert_eq!(holds(near_can()), Some(ground()), "nothing moved");
    // What it holds can go, and then it takes the other.
    a.act("test:put", Some(rack()), item(vessel()))
        .expect("put down");
    a.act("test:take", Some(near_can()), none())
        .expect("one again");

    // Handed over: with free hands yes, with one of them full no, and the giver keeps it.
    let beside = point(Vec3::new(-40_500_000, 0, 30_000_000));
    b.act("test:walk", Some(ground()), beside)
        .expect("b walks beside a");
    let offer = offers(&run, &mut a, near_can());
    b.act("activity:accept", Some(offer), none())
        .expect("b's hands are free");
    assert_eq!(holds(near_can()), Some(w2()));
    a.act("test:take", Some(vessel()), none())
        .expect("a's are too");
    let offer = offers(&run, &mut a, vessel());
    let handed = b.act("activity:accept", Some(offer), none());
    println!("#11558 handed a second: {handed:?} {:?}", b.detail());
    assert_eq!(handed, Err("rule-said-no".to_owned()));
    assert_eq!(b.detail().as_deref(), Some(SAID));
    assert_eq!(holds(vessel()), Some(w1()), "still the giver's");
    run.stop();
}

/// The core's own refusal comes first, and the way on it names is one the rule has nothing against.
#[test]
fn i11558_a_refusal_names_no_act_the_rule_is_against() {
    let throws = |tag: &str, rule: Option<&[u8]>| {
        let (run, mut a, _b) = ruled(tag, rule);
        let threw = a.act(
            "test:throw_from_end_a_to_end_b",
            Some(court()),
            BTreeMap::new(),
        );
        assert_eq!(threw, Err("not-permitted".to_owned()));
        let detail = a.detail().unwrap_or_default();
        println!("#11558 {tag}: {detail}");
        run.stop();
        detail
    };
    assert!(throws("i11558-way", None).contains("play_at_end_a"));
    let never = says(b"not in here!", ANSWERS);
    assert!(!throws("i11558-no-way", Some(&never)).contains("play_at_end_a"));
}

/// One that never ends, one that crashes, one whose words are no text, and one that is no module.
#[test]
fn i11558_a_rule_that_fails_is_against_nothing() {
    for (tag, rule) in [
        ("i11558-loops", module([0; 12], LOOPS)),
        ("i11558-crashes", module([0; 12], &[0x00])),
        ("i11558-mute", module([-1; 12], ANSWERS)),
        ("i11558-text", b"no module".to_vec()),
    ] {
        let (run, mut a, _b) = ruled(tag, Some(&rule));
        for thing in [vessel(), near_can()] {
            let took = a.act("test:take", Some(thing), BTreeMap::new());
            assert!(took.is_ok(), "{tag}: {took:?} {:?}", a.detail());
        }
        run.stop();
    }
}
