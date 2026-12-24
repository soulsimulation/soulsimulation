//! A count is changed as an act's effects are written, never from a number read earlier (`sim::forms::recount`), on a
//! served world (lockstep, 50 ms a tick). The thing is a ticket stand. A Soul hangs a cart that walkers go round on it,
//! out of the way, for which there is a ticket more: that act waits for the walkers' maps before it is written. Another
//! Soul moves a ticket from the stand into a till beside it meanwhile.
//! `cargo test -p worldd --test acts counts -- --nocapture`.
use super::*;

/// The tickets of the stand, and of the till.
const LEFT: u64 = 29;
/// Whether somebody signed at the stand.
const SIGNED: &str = r#",
        "signed": { "n": 31, "type": "int", "default": 0, "min": 0, "max": 1, "audience": { "rule": "everyone" } }"#;

fn stand() -> Id {
    id(170)
}
fn till() -> Id {
    id(171)
}

/// [`with_these`], with the stand and the till.
fn stand_kinds() -> Json {
    let state = |has: i64, more: &str| {
        format!(
            r#"{{ "left": {{ "n": 29, "type": "int", "unit": "count", "default": {has}, "min": 0, "max": 9,
        "audience": {{ "rule": "everyone" }} }}{more} }}"#
        )
    };
    let left = |has, more: &str| format!(r#""state": {}"#, state(has, more));
    let stand = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:ticket_stand", "owner": "thing",
      "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 }} }},
      "slots": {{ "hook_1": {{ "admits": "thing", "most": 1, "at_mm": [-300, 1200, 0], "stand": "front" }} }},
      {},
      "geometry": {{ "bounds_mm": [1000, 1400, 100] }},
      "forms": {{
        "clear_the_way": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "takes": {{ "item": {{ "type": "thing", "select": {{ "of": "things", "kind": "test:cart", "in": "here",
            "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
          "effects": [{{ "change": "reparent", "what": {{ "arg": "item" }}, "into": "hook_1", "event": "cleared" }},
            {{ "change": "set", "field": "left", "by": 1, "event": "given_back" }}] }},
        "take_a_ticket": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{{ "change": "set", "field": "left", "by": -1, "event": "handed_out" }}] }},
        "swap_a_ticket": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{{ "change": "set", "field": "left", "by": -1, "event": "handed_out" }},
            {{ "change": "create", "kind": "{ghost}", "into": "actor_hand", "event": "haunted" }}] }},
        "take_a_tag": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{{ "change": "create", "kind": "test:tag", "into": "actor_hand", "event": "handed_out" }}] }},
        "pay": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [{{ "step": "wait", "us": 300000 }}],
          "effects": [{{ "change": "transfer", "field": "left", "from": {{ "held": "test:tag" }}, "into": "this",
            "amount": 1, "event": "paid" }}] }},
        "pay_and_sign": {{ "who": "anyone", "starts": "act", "needs": [],
          "steps": [{{ "step": "wait", "us": 300000 }}],
          "effects": [{{ "change": "transfer", "field": "left", "from": {{ "held": "test:tag" }}, "into": "this",
            "amount": 1, "event": "paid" }}, {{ "change": "set", "field": "signed", "to": 1, "event": "signed" }}] }},
        "wait_for_a_ghost": {{ "who": "anyone", "starts": "act", "needs": [],
          "steps": [{{ "step": "wait", "us": 300000 }}],
          "effects": [{{ "change": "create", "kind": "{ghost}", "into": "actor_hand", "event": "haunted" }}] }} }} }}"#,
        left(5, SIGNED),
        ghost = full("test:ghost", 0xff)
    );
    let till = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:till", "owner": "thing", {},
      "geometry": {{ "bounds_mm": [200, 200, 200] }},
      "forms": {{
        "take_one_over": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "takes": {{ "from": {{ "type": "thing", "select": {{ "of": "things", "kind": "test:ticket_stand", "in": "here",
            "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
          "effects": [{{ "change": "transfer", "field": "left", "from": {{ "arg": "from" }}, "into": "this",
            "amount": 1, "event": "taken_over" }}] }} }} }}"#,
        left(0, "")
    );
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    let Some((_, Json::Obj(tag))) = all.iter_mut().find(|(k, _)| k == TAG) else {
        unreachable!("the tags")
    };
    tag.push(("state".into(), parse(&state(2, "")).unwrap()));
    all.push(("test:ticket_stand".into(), parse(&stand).unwrap()));
    all.push(("test:till".into(), parse(&till).unwrap()));
    Json::Obj(all)
}

/// The world with both, and the cart, each within reach of whoever uses it.
fn stand_world() -> Replica {
    let g = ground();
    let (on, mut cart) = create(id(161), CART, g, spot(-1_000_000, 3_000_000));
    if let Change::Create { fields, .. } = &mut cart {
        let row = [0, 0, 300, 300, 0, 0, 400].map(Value::Uint).to_vec();
        let solids = Value::Array(vec![Value::Array(row)]);
        fields.insert(sim::ground::scene::F_SOLIDS, solids);
    }
    let at = |thing, entry: &str, p| borrowing(create(thing, "test:borrower", g, p), entry, &[]);
    let more = vec![
        (on, cart),
        at(stand(), "test:ticket_stand", spot(400_000, 3_000_000)),
        at(till(), "test:till", spot(1_000_000, 2_900_000)),
    ];
    laid_out(false, &[], more)
}

/// How many tickets `thing` has, `most` where none was moved.
fn left(w: &Laid, thing: Id, most: i64) -> i64 {
    let r = w.now();
    let t = r.tree();
    let node = t.handle(thing).and_then(|h| t.node(h)).expect("it");
    let has = node.fields().get(&LEFT).and_then(replica::sky::as_int);
    has.unwrap_or(most)
}

fn about(thing: Id) -> BTreeMap<u64, Value> {
    let named = Value::Array(vec![Value::Bytes(b"from".to_vec()), thing.to_value()]);
    p(&[(1, Value::Array(vec![named]))])
}

/// One Soul clears a cart out of the way and gives a ticket for it, as another takes a ticket over into the till: the
/// first act waits for the walkers' maps, and whichever is written first, both changes of the stand's count stand.
#[test]
fn i10484_two_who_change_one_count_at_once_both_count() {
    let mut told = Vec::new();
    for at in 18..=24 {
        let store = Mem::with(Vec::new());
        let w = Laid::edited(stand_world(), store, town, stand_kinds(), None);
        let ask = intent_bytes(w1(), 1, "test:clear_the_way", Some(stand()), none());
        let cleared = sent_at(&w, 20, ask);
        let ask = intent_bytes(w2(), 1, "test:take_one_over", Some(till()), about(stand()));
        let taken = sent_at(&w, at, ask);
        ran_to(&w, 80);
        let said = [last_word(&cleared), last_word(&taken)];
        let there = parent(&w.now(), id(161));
        let has = (left(&w, stand(), 5), left(&w, till(), 0));
        w.run.stop();
        println!("#10484 cleared at 20, taken over at {at}: {said:?}, {has:?} left");
        told.push((at, said, there, has));
    }
    for (at, said, there, has) in told {
        assert_eq!(said, [Ok(()), Ok(())], "{at}");
        assert_eq!(there, (Some(stand()), Some(1)), "{at}: the cart hangs");
        assert_eq!(has, (5, 1), "{at}: one given, one taken over");
    }
}

/// Two take a ticket in the same tick, and the world refuses to write what one of them also makes (a thing of a kind it does
/// not know): the other's ticket alone is gone, whichever of the two came first.
#[test]
fn i10484_an_act_does_not_count_on_one_that_is_refused() {
    let forms = [(w1(), "test:swap_a_ticket"), (w2(), "test:take_a_ticket")];
    for order in [[0, 1], [1, 0]] {
        let w = Laid::edited(
            stand_world(),
            Mem::with(Vec::new()),
            town,
            stand_kinds(),
            None,
        );
        let asked = order.map(|n| {
            let (who, form) = forms[n];
            sent_at(&w, 20, intent_bytes(who, 1, form, Some(stand()), none()))
        });
        ran_to(&w, 40);
        let said = asked.map(|rx| last_word(&rx).map_err(|(name, _)| name));
        let has = left(&w, stand(), 5);
        w.run.stop();
        println!("#10484 {order:?}: {said:?}, {has} left");
        let told = [Err("kind-not-in-header".to_owned()), Ok(())];
        assert_eq!(said, order.map(|n| told[n].clone()));
        assert_eq!(has, 4, "{order:?}: one was handed out");
    }
}

/// How `form`, done at the stand with a tag that has two tickets in hand, ends: what it and the edit are told, the tickets
/// of the stand and of the tag, whether it is signed for, and how the world's runs ended. Another Soul's act ends in the
/// same tick and is refused by the world; `edit`: the creator takes the tag's tickets away, asked at that tick.
type Paid = (Vec<Result<(), String>>, (i64, i64), bool, Vec<String>);
fn paid(form: &str, edit: Option<i64>) -> Paid {
    let creator = id(99);
    let store = Mem::with(Vec::new());
    let mut w = Laid::edited(stand_world(), store, town, stand_kinds(), Some(creator));
    w.one(5, 20, w1(), "test:take_a_tag", stand(), none())
        .expect("a tag in hand");
    let tag = {
        let r = w.now();
        let t = r.tree();
        let hers = t.children(t.handle(w1()).unwrap()).unwrap_or(&[]);
        let tag = (hers.iter().filter_map(|h| t.node(*h)))
            .find(|n| n.kind().as_str().starts_with("test:tag"));
        tag.expect("the tag").id()
    };
    let ghost = intent_bytes(w2(), 2, "test:wait_for_a_ghost", Some(stand()), none());
    let ghost = sent_at(&w, 40, ghost);
    let pays = sent_at(&w, 40, intent_bytes(w1(), 3, form, Some(stand()), none()));
    let taken = edit.map(|at| {
        let set = replica::edit::Op::Set {
            node: replica::edit::Ref::Node(tag),
            field: LEFT,
            to: Value::Uint(0),
        };
        let asked = replica::edit::wire::parameters(&[set]);
        creator_asks(&w, (creator, 1), asked, at)
    });
    ran_to(&w, 80);
    let said = ([Some(ghost), Some(pays), taken].into_iter().flatten())
        .map(|rx| last_word(&rx).map_err(|(name, _)| name))
        .collect();
    let has = (left(&w, stand(), 5), left(&w, tag, 2));
    let signed = {
        let r = w.now();
        let t = r.tree();
        let stand = t.handle(stand()).and_then(|h| t.node(h)).expect("it");
        stand.fields().get(&31) == Some(&Value::Uint(1))
    };
    let ends = endings(&w.run);
    w.run.stop();
    (said, has, signed, ends)
}

/// A creator takes the tickets out of a Soul's hand in the very tick in which it pays with one, while the world refuses
/// another's act of that tick: the payment moves nothing, and what the act writes after it, and its end, stand. (It is
/// worked out twice in that tick, and is one entry then where it was two.)
#[test]
fn i10484_a_payment_that_moves_nothing_any_more_takes_nothing_else_with_it() {
    let mut told = Vec::new();
    for form in ["test:pay", "test:pay_and_sign"] {
        let plain = paid(form, None);
        println!("#10484 {form}: {plain:?}");
        for at in 38..=50 {
            let got = paid(form, Some(at));
            println!("#10484 {form}, the hand emptied at {at}: {got:?}");
            told.push((form, at, plain.clone(), got));
        }
    }
    for (form, at, plain, (said, (stand, tag), signed, ends)) in told {
        let refused = Err("kind-not-in-header".to_owned());
        assert_eq!(plain.0, [refused.clone(), Ok(())], "{form}");
        assert_eq!((plain.1, plain.2), ((6, 1), form == "test:pay_and_sign"));
        assert_eq!(said, [refused, Ok(()), Ok(())], "{form} {at}");
        assert!(
            [(5, 0), (6, 0)].contains(&(stand, tag)),
            "{form} {at}: {stand} and {tag}"
        );
        assert_eq!((signed, ends), (plain.2, plain.3), "{form} {at}");
    }
}
