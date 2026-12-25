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

/// TRIAL: two racks, each with a place for a cart. Whoever hangs a cart on one takes a ticket for it from the stand:
/// the acts are on different things and share the stand's count alone. Both wait for the walkers' maps.
fn racks_kinds() -> Json {
    let rack = r#"{ "format": "souls-entry/1", "kind": "test:till", "owner": "thing",
      "slots": { "hook_1": { "admits": "thing", "most": 1, "at_mm": [0, 1200, 0] } },
      "state": { "left": { "n": 29, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9,
        "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [200, 1400, 200] },
      "forms": { "hang_for_one": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:cart", "in": "here",
              "anchor": "me", "order": "nearest", "rank": 1 } },
            "from": { "type": "thing", "select": { "of": "things", "kind": "test:ticket_stand", "in": "here",
              "anchor": "me", "order": "nearest", "rank": 1 } } },
          "effects": [{ "change": "reparent", "what": { "arg": "item" }, "into": "hook_1", "event": "hung" },
            { "change": "transfer", "field": "left", "from": { "arg": "from" }, "into": "this",
              "amount": 1, "event": "taken_over" }] } } }"#;
    let Json::Obj(mut all) = stand_kinds() else { unreachable!() };
    all.retain(|(kind, _)| kind != "test:till");
    all.push(("test:till".into(), parse(rack).unwrap()));
    Json::Obj(all)
}

#[test]
fn trial_two_carts_hung_on_two_racks_at_once_each_take_a_ticket() {
    let g = ground();
    let cart = |thing, p| {
        let (on, mut cart) = create(thing, CART, g, p);
        if let Change::Create { fields, .. } = &mut cart {
            let row = [0, 0, 300, 300, 0, 0, 400].map(Value::Uint).to_vec();
            fields.insert(sim::ground::scene::F_SOLIDS, Value::Array(vec![Value::Array(row)]));
        }
        (on, cart)
    };
    let at = |thing, entry: &str, p| borrowing(create(thing, "test:borrower", g, p), entry, &[]);
    let args = |item: Id| {
        let one = |k: &[u8], thing: Id| Value::Array(vec![Value::Bytes(k.to_vec()), thing.to_value()]);
        p(&[(1, Value::Array(vec![one(b"from", stand()), one(b"item", item)]))])
    };
    let mut told = Vec::new();
    for tick in 18..=23 {
        let more = vec![
            cart(id(161), spot(-1_000_000, 3_000_000)),
            cart(id(172), spot(1_200_000, 3_000_000)),
            at(stand(), "test:ticket_stand", spot(100_000, 3_000_000)),
            at(id(173), "test:till", spot(-400_000, 2_900_000)),
            at(id(174), "test:till", spot(600_000, 2_900_000)),
        ];
        let w = Laid::edited(laid_out(false, &[], more), Mem::with(Vec::new()), town, racks_kinds(), None);
        let one = sent_at(&w, 20, intent_bytes(w1(), 1, "test:hang_for_one", Some(id(173)), args(id(161))));
        let two = sent_at(&w, tick, intent_bytes(w2(), 1, "test:hang_for_one", Some(id(174)), args(id(172))));
        ran_to(&w, 80);
        let said = [&one, &two].map(|rx| last_word(rx).map_err(|e| format!("{e:?}")));
        let hang = [(id(161), id(173)), (id(172), id(174))].map(|(c, r)| parent(&w.now(), c).0 == Some(r));
        let has = [(stand(), 5), (id(173), 0), (id(174), 0)].map(|(t, most)| left(&w, t, most));
        w.run.stop();
        println!("\nTRIAL at 20 and {tick}: {has:?} on the stand and the racks, hung {hang:?}, {said:?}");
        told.push((tick, said, hang, has));
    }
    let wrong: Vec<_> = told.iter().filter(|(_, _, hang, has)| *hang != [true, true] || *has != [3, 1, 1]).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}
