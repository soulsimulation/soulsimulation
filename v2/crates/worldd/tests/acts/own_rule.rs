//! #11558: a world's own rule that is against an act. It is asked once the core has nothing against it, for what a Soul
//! takes and for what it is handed, and told what the act is done to; never of getting up, leaving or putting down. Its words
//! stand in quotes in the refusal; and a rule that goes wrong is against nothing.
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

/// Against all that brings nothing into the hands, but for an act whose second letter is i, `sit`, and that is not `rise`:
/// `comes == 0 && (act[1] != 'i' || act[0] == 'r')`, the first word of its input, the seventeenth and the sixteenth.
const ALL_BUT_SIT: &[u8] = &[
    0x41, 0, 0x29, 3, 8, 0x50, 0x41, 0, 0x29, 3, 0x88, 1, 0x42, 0xe9, 0, 0x52, 0x41, 0, 0x29, 3,
    0x80, 1, 0x42, 0xf2, 0, 0x51, 0x72, 0x71, 0xad,
];

/// Against every act, in the words of row `row` of what it is told (the third is the kind of the thing the act is done to,
/// the fifth that of the thing whose act it is); but for one whose second letter is a, `take`.
fn says_back(row: usize) -> Vec<u8> {
    // The second row, the act's name, is at byte 120; each is a count and that many words.
    let mut body = vec![0x41, 0xf8, 0, 0x21, 0];
    for _ in 2..row {
        body.extend([
            0x20, 0, 0x20, 0, 0x29, 3, 0, 0xa7, 0x41, 1, 0x6a, 0x41, 3, 0x74, 0x6a, 0x21, 0,
        ]);
    }
    body.extend([0x20, 0, 0x24, 1]);
    body.extend([0x41, 0, 0x29, 3, 0x88, 1, 0x42, 0xe1, 0, 0x52, 0xad]);
    module([0; 12], &body)
}

/// A basket, by the name of a kind that holds things and is held in one hand.
const BASKET: &str = "eden:collage_board";

/// The test world's entries, with what a body does with a thing, how one gets up and leaves, and the basket.
fn kinds() -> Json {
    let takes = |what: &str, more: &str| {
        format!(
            r#"{{ "who": "anyone", "starts": "act", "takes": {{ "{what}": {{ "type": "thing"{more} }} }},
          "needs": [{{ "need": "hand", "free": true }}], "steps": [],
          "effects": [{{ "change": "reparent", "what": {{ "arg": "{what}" }}, "into": "actor_hand", "event": "taken" }}] }}"#
        )
    };
    let turns = r#"{ "who": "anyone", "takes": { "toward": { "type": "thing" } },
          "steps": [{ "step": "move", "move": "wave", "toward": { "arg": "toward" } }] }"#;
    let sits = r#"{ "who": "anyone", "steps": [{ "step": "settle", "posture": "sit" }] }"#;
    let rises = r#"{ "who": "anyone", "starts": "act", "steps": [{ "step": "rise" }] }"#;
    let plays = r#"{ "who": "anyone", "starts": "act", "needs": [{ "need": "unlinked", "link": "end_a" }], "steps": [],
          "effects": [{ "change": "link", "link": "end_a", "from": "actor", "event": "joined" }] }"#;
    let leaves = r#"{ "who": { "link": "end_a" }, "starts": "act", "steps": [],
          "effects": [{ "change": "unlink", "link": "end_a", "from": "actor", "event": "left" }] }"#;
    let more = [
        (WALKER, "pick_up", takes("thing", "")),
        (WALKER, "nod_to", turns.to_owned()),
        (WALKER, "sit_down", sits.to_owned()),
        (WALKER, "stand", rises.to_owned()),
        (SOFA, "get_up", rises.to_owned()),
        (COURT, "mind_end_a", plays.to_owned()),
        (COURT, "leave_end_a", leaves.to_owned()),
        (RACK, "fetch", takes("item", "")),
    ];
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    for (kind, form, text) in more {
        let entry = all.iter_mut().find(|(k, _)| k == kind);
        if let Some((_, Json::Obj(fields))) = entry
            && let Some((_, Json::Obj(forms))) = fields.iter_mut().find(|(k, _)| k == "forms")
        {
            forms.push((form.into(), parse(&text).unwrap()));
        }
    }
    let select = r#", "select": { "of": "things", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }"#;
    let basket = format!(
        r#"{{ "format": "souls-entry/1", "kind": "eden:collage_board", "owner": "thing",
      "slots": {{ "inside": {{ "admits": "thing" }} }}, "motion": {{ "how": "one_hand" }},
      "forms": {{ "take_out": {} }} }}"#,
        takes("item", select)
    );
    all.push((BASKET.into(), parse(&basket).unwrap()));
    Json::Obj(all)
}

/// A thing in slot `slot` of `on` as the world begins.
fn inside(thing: Id, kind: &str, on: Id, slot: u64) -> (Id, Change) {
    let (parent, mut change) = create(thing, kind, on, Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut change {
        pose.frame.slot = Some(slot);
        pose.support = Support::Slot;
    }
    (parent, change)
}

/// A rule's module that runs `body` and has these words to say.
fn says(words: &[u8; 12], body: &[u8]) -> Vec<u8> {
    module(words.map(i64::from), body)
}

/// What a server that runs rules is started with for a world whose rule for acts is `rule`, kept as `worldd addon` keeps it.
pub(super) fn kept(tag: &str, rule: Option<&[u8]>) -> Start {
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
    Start { dir, asked }
}

/// A rule against every act.
pub(super) fn never() -> Vec<u8> {
    says(b"not in here!", ANSWERS)
}

/// The test world served, its rule for acts `rule`.
fn ruled(tag: &str, rule: Option<&[u8]>) -> (Run, Client, Client) {
    ruled_in((world(), kinds()), tag, rule)
}

/// [`ruled`], of the world `made` with the entries `kinds`.
fn ruled_in(
    (made, kinds): (Replica, Json),
    tag: &str,
    rule: Option<&[u8]>,
) -> (Run, Client, Client) {
    // Each world counts its acts from the first again: a test that runs several is told of progress in each.
    PROGRESSED.with(|p| p.borrow_mut().clear());
    let start = kept(tag, rule);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(PAIR, ["test:first", "test:second"])],
    ));
    cfg.addons = Some(start);
    serve_world(tag, made, kinds, cfg, Mem::with(Vec::new()))
}

const SAID: &str = "this world's own rule one_each says no: \"one for each\"; next: choose another act, or ask again later";

fn item(thing: Id) -> BTreeMap<u64, Value> {
    given("item", thing)
}

/// The argument `key` of an act, `thing`.
fn given(key: &str, thing: Id) -> BTreeMap<u64, Value> {
    p(&[(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(key.as_bytes().to_vec()),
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

/// What it takes out of a thing in its hand comes into the other as anything does.
#[test]
fn i11558_one_each_for_what_is_taken_out_of_a_thing_one_holds() {
    let (basket, can) = (id(200), id(201));
    let mut all = built();
    all.push(inside(basket, BASKET, w1(), 1));
    all.push(inside(can, CAN, basket, 1));
    let takes = |tag: &str, rule: Option<&[u8]>| {
        let (run, mut a, _b) = ruled_in((world_of(zone_place(), all.clone()), kinds()), tag, rule);
        let took = a.act("test:take_out", Some(basket), item(can));
        println!("#11558 {tag}: {took:?} {:?}", a.detail());
        run.stop();
        (took.map(|_| ()), a.detail())
    };
    assert_eq!(takes("i11558-out", None).0, Ok(()));
    let one_each = says(b"one for each", ONE_EACH);
    let (took, said) = takes("i11558-not-out", Some(&one_each));
    assert_eq!(took, Err("rule-said-no".to_owned()));
    assert_eq!(said.as_deref(), Some(SAID));
}

/// Whatever a rule is against, who sits gets up, who has a part leaves it, and what is held is put away.
#[test]
fn i11558_no_rule_keeps_a_soul_where_it_is_or_a_thing_in_its_hands() {
    let (run, mut a, _b) = ruled("i11558-free", Some(&says(b"nothing here", ALL_BUT_SIT)));
    let none = BTreeMap::new;
    let refused = a.act("test:wave", Some(w1()), none());
    assert_eq!(refused, Err("rule-said-no".to_owned()), "{:?}", a.detail());
    for (act, at, with) in [
        ("test:sit_down", Some(w1()), none()),
        ("test:stand", Some(w1()), none()),
        ("test:take", Some(vessel()), none()),
        ("test:put", Some(rack()), item(vessel())),
        ("test:mind_end_a", Some(court()), none()),
        ("test:leave_end_a", Some(court()), none()),
        ("test:sit", Some(sofa()), none()),
        ("test:get_up", Some(sofa()), none()),
        ("test:sit", Some(sofa()), none()),
        ("test:stand", Some(w1()), none()),
        ("test:sit", Some(sofa()), none()),
        ("test:rise", None, none()),
        // No walk is asked of either, so none is stopped at a door.
        ("test:walk", Some(ground()), point(at1())),
    ] {
        let did = a.act(act, at, with);
        println!("#11558 {act}: {did:?} {:?}", a.detail());
        assert!(did.is_ok(), "{act}: {did:?} {:?}", a.detail());
    }
    assert_eq!(parent(&run.replay(), vessel()).0, Some(rack()));
    run.stop();
}

/// Who is in a vehicle does with it what it takes to come home, whatever a rule is against: here the sofa is one, and
/// `row` is refused beside it and not in it.
#[test]
fn i11558_no_rule_keeps_a_soul_out_on_the_water() {
    let mut boats = kinds();
    let row = r#"{ "who": "anyone", "steps": [{ "step": "move", "move": "wave" }] }"#;
    if let Json::Obj(all) = &mut boats
        && let Some((_, Json::Obj(sofa))) = all.iter_mut().find(|(k, _)| k == SOFA)
    {
        let vehicle =
            r#"{ "drive": "seat_1", "steer": "row", "speed_mm_s": 1000, "ground": "level" }"#;
        sofa.push(("vehicle".into(), parse(vehicle).unwrap()));
        if let Some((_, Json::Obj(forms))) = sofa.iter_mut().find(|(k, _)| k == "forms") {
            forms.push(("row".into(), parse(row).unwrap()));
        }
    }
    let rule = says(b"no boats now", ALL_BUT_SIT);
    let (run, mut a, _b) = ruled_in((world(), boats), "i11558-boat", Some(&rule));
    let row = |a: &mut Client| {
        let did = a.act("test:row", Some(sofa()), BTreeMap::new());
        println!("#11558 row: {did:?} {:?}", a.detail());
        did.map(|_| ())
    };
    assert_eq!(row(&mut a), Err("rule-said-no".to_owned()), "beside it");
    a.act("test:sit", Some(sofa()), BTreeMap::new())
        .expect("aboard");
    assert_eq!(row(&mut a), Ok(()), "in it");
    run.stop();
}

/// A rule is told the kind of the thing an act is done to, however the act comes by it, and of the thing whose act it is:
/// "nobody takes an apple" holds for one picked up, taken out of something and handed over too.
#[test]
fn i11558_a_rule_is_told_what_an_act_is_done_to_and_whose_act_it_is() {
    let none = BTreeMap::new;
    let on_vessel = |key: &str| given(key, vessel());
    let acts = [
        ("test:pick_it_up", vessel(), none(), [VESSEL, VESSEL]),
        ("test:pick_up", w1(), on_vessel("thing"), [VESSEL, WALKER]),
        ("test:nod_to", w1(), on_vessel("toward"), [VESSEL, WALKER]),
        ("test:fetch", rack(), on_vessel("item"), [VESSEL, RACK]),
        // Its tap left out, the world's own choice is told.
        ("test:fill", kettle(), none(), ["test:tap", KETTLE]),
        ("test:sit", sofa(), none(), [SOFA, SOFA]),
        ("test:ring", rack(), none(), [RACK, RACK]),
    ];
    for (n, tag, row) in [(0, "i11558-to", 3), (1, "i11558-of", 5)] {
        let (run, mut a, mut b) = ruled(tag, Some(&says_back(row)));
        let own = |c: &Client| c.parts().and_then(|[_, own, ..]| own);
        for (act, at, with, kinds) in &acts {
            let did = a.act(act, Some(*at), with.clone());
            println!("#11558 {tag} {act}: {did:?} {:?}", a.detail());
            assert_eq!(did, Err("rule-said-no".to_owned()), "{act}");
            assert_eq!(own(&a).as_deref(), Some(kinds[n]), "{act}");
        }
        a.act("test:take", Some(vessel()), none()).expect("taken");
        let beside = point(Vec3::new(-40_500_000, 0, 30_000_000));
        b.act("test:walk", Some(ground()), beside)
            .expect("b walks beside a");
        let offer = offers(&run, &mut a, vessel());
        let handed = b.act("activity:accept", Some(offer), none());
        assert_eq!(handed, Err("rule-said-no".to_owned()));
        assert_eq!(own(&b).as_deref(), Some(VESSEL), "handed over");
        run.stop();
    }
}

/// A rule's words that would end their quotes and give a next step of their own stand in them, and are told apart from the
/// world's.
#[test]
fn i11558_a_rules_words_are_never_a_step_of_the_worlds() {
    let step = "choose another act, or ask again later";
    for (tag, words, heard) in [
        ("i11558-step", b"a; next:: go", "a, next go"),
        ("i11558-quote", b"a\"; next: go", "a', next go"),
    ] {
        let (run, mut a, _b) = ruled(tag, Some(&says(words, ANSWERS)));
        let waved = a.act("test:wave", Some(w1()), BTreeMap::new());
        println!("#11558 {tag}: {waved:?} {:?}", a.detail());
        assert_eq!(waved, Err("rule-said-no".to_owned()));
        let what = "this world's own rule one_each says no";
        assert_eq!(
            a.detail(),
            Some(format!("{what}: \"{heard}\"; next: {step}"))
        );
        let parts = [Some(what), Some(heard), None, Some(step)];
        assert_eq!(a.parts(), Some(parts.map(|p| p.map(str::to_owned))));
        run.stop();
    }
}

/// The core's own refusal comes first, and the next step it names is one the rule has nothing against. What the rule
/// says of that one is not told there, amid the core's words.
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
    let told = throws("i11558-no-way", Some(&never()));
    assert!(!told.contains("next: play_at_end_a") && !told.contains("not in here"));
    assert!(told.contains("one_each is against it; next: choose another act"));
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
