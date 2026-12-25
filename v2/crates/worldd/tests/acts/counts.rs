//! A count is changed as an act's effects are written, never from a number read earlier (`sim::forms::recount`), on a
//! served world (lockstep, 50 ms a tick). The thing is a ticket stand. A Soul hangs a cart that walkers go round on it,
//! out of the way, for which there is a ticket more: that act waits for the walkers' maps before it is written. Another
//! Soul moves a ticket from the stand into a till beside it meanwhile.
//! `cargo test -p worldd --test acts counts -- --nocapture`.
use super::*;

/// The tickets of the stand, and of the till.
const LEFT: u64 = 29;

fn stand() -> Id {
    id(170)
}
fn till() -> Id {
    id(171)
}

/// [`with_these`], with the stand and the till.
fn stand_kinds() -> Json {
    let left = |has: i64| {
        format!(
            r#""state": {{ "left": {{ "n": 29, "type": "int", "unit": "count", "default": {has}, "min": 0, "max": 9,
        "audience": {{ "rule": "everyone" }} }} }}"#
        )
    };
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
            {{ "change": "create", "kind": "{}", "into": "actor_hand", "event": "haunted" }}] }} }} }}"#,
        left(5),
        full("test:ghost", 0xff)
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
        left(0)
    );
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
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

/// TRIAL: two carts, each hung on the stand by another Soul, a ticket more for each; and two who hang the same cart.
/// Both acts wait for the walkers' maps; asked in one tick they share one.
fn two_carts() -> (Replica, Json) {
    let text = r#"{ "hook_1": { "admits": "thing", "most": 1, "at_mm": [-300, 1200, 0], "stand": "front" },
        "hook_2": { "admits": "thing", "most": 1, "at_mm": [300, 1200, 0], "stand": "front" } }"#;
    let Json::Obj(mut all) = stand_kinds() else { unreachable!() };
    for (kind, entry) in &mut all {
        if kind != "test:ticket_stand" {
            continue;
        }
        let Json::Obj(fields) = entry else { unreachable!() };
        for (k, v) in fields.iter_mut() {
            if k == "slots" {
                *v = parse(text).unwrap();
            }
            if k == "forms" {
                let Json::Obj(forms) = v else { unreachable!() };
                let form = |hook: &str| parse(&format!(r#"{{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "takes": {{ "item": {{ "type": "thing", "select": {{ "of": "things", "kind": "test:cart", "in": "here",
            "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
          "effects": [{{ "change": "reparent", "what": {{ "arg": "item" }}, "into": "{hook}", "event": "cleared" }},
            {{ "change": "set", "field": "left", "by": 1, "event": "given_back" }}] }}"#)).unwrap();
                forms.push(("hang_1".into(), form("hook_1")));
                forms.push(("hang_2".into(), form("hook_2")));
            }
        }
    }
    let g = ground();
    let cart = |thing, p| {
        let (on, mut cart) = create(thing, CART, g, p);
        if let Change::Create { fields, .. } = &mut cart {
            let row = [0, 0, 300, 300, 0, 0, 400].map(Value::Uint).to_vec();
            fields.insert(sim::ground::scene::F_SOLIDS, Value::Array(vec![Value::Array(row)]));
        }
        (on, cart)
    };
    let more = vec![
        cart(id(161), spot(-1_000_000, 3_000_000)),
        cart(id(172), spot(1_000_000, 3_000_000)),
        borrowing(create(stand(), "test:borrower", g, spot(400_000, 3_000_000)), "test:ticket_stand", &[]),
    ];
    (laid_out(false, &[], more), Json::Obj(all))
}

fn item(thing: Id) -> BTreeMap<u64, Value> {
    let named = Value::Array(vec![Value::Bytes(b"item".to_vec()), thing.to_value()]);
    p(&[(1, Value::Array(vec![named]))])
}

fn trial(second: Id) -> Vec<(i64, [Result<(), String>; 2], [Option<Id>; 2], i64)> {
    (17..=23).map(|at| {
        let (world, kinds) = two_carts();
        let w = Laid::edited(world, Mem::with(Vec::new()), town, kinds, None);
        let one = sent_at(&w, 20, intent_bytes(w1(), 1, "test:hang_1", Some(stand()), item(id(161))));
        let two = sent_at(&w, at, intent_bytes(w2(), 1, "test:hang_2", Some(stand()), item(second)));
        ran_to(&w, 80);
        let said = [&one, &two].map(|rx| last_word(rx).map_err(|e| format!("{e:?}")));
        let there = [id(161), id(172)].map(|c| parent(&w.now(), c).0.filter(|p| *p == stand()));
        let has = left(&w, stand(), 5);
        w.run.stop();
        println!("TRIAL second {second:?} hung at 20 and {at}: {said:?}, on the stand {there:?}, {has} left");
        (at, said, there, has)
    }).collect()
}

#[test]
fn trial_two_carts_hung_at_once_both_count() {
    let told = trial(id(172));
    for (at, said, there, has) in told {
        let done = said.iter().filter(|s| s.is_ok()).count() as i64;
        assert_eq!(done, 2, "{at}: {said:?}");
        assert!(there.iter().all(Option::is_some), "{at}");
        assert_eq!(has, 5 + done, "{at}: a ticket more for each");
    }
}

#[test]
fn trial_one_cart_hung_by_two_at_once_counts_as_often_as_told() {
    let told = trial(id(161));
    let mut wrong = Vec::new();
    for (at, said, _, has) in told {
        let done = said.iter().filter(|s| s.is_ok()).count() as i64;
        if has != 5 + done || (at == 20 && done != 1) {
            wrong.push((at, said, has));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
