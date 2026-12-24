//! A count is changed as an act's effects are written, never from a number read earlier (`sim::forms::recount`), on a
//! served world (lockstep, 50 ms a tick). The thing is a ticket stand: a roll of tickets, each handed out with the place
//! beside the stand. A Soul may also hang a cart that walkers go round on the stand, out of the way, for which there is a
//! ticket more: that act waits for the walkers' maps before it is written.
//! `cargo test -p worldd --test acts counts -- --nocapture`.
use super::*;

/// The stand's tickets.
const LEFT: u64 = 29;

/// [`with_these`], the hooks being the ticket stand.
fn stand_kinds() -> Json {
    let stand = r#"{ "format": "souls-entry/1", "kind": "test:pegs", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 },
        "by": { "role": "stand", "at_mm": [1500, 0, 600] } },
      "slots": { "hook_1": { "admits": "thing", "most": 1, "at_mm": [-300, 1200, 0], "stand": "front" },
        "hook_2": { "admits": "thing", "most": 1, "at_mm": [300, 1200, 0], "stand": "front" },
        "nook": { "admits": "body", "most": 1, "at_mm": [1500, 0, 0], "stand": "by" } },
      "state": {
        "left": { "n": 29, "type": "int", "unit": "count", "default": 5, "min": 0, "max": 9, "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [1000, 1400, 100] },
      "forms": {
        "take_a_ticket": { "who": "anyone", "starts": "act",
          "takes": { "place": { "type": "slot",
            "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 } } },
          "needs": [{ "need": "state", "field": "left", "at_least": 1 }, { "need": "slot_free", "slot": { "arg": "place" } }],
          "steps": [{ "step": "walk_to", "point": { "arg": "place" } }],
          "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "place" }, "event": "stood_by" },
            { "change": "set", "field": "left", "by": -1, "event": "handed_out" },
            { "change": "create", "kind": "test:tag", "into": "actor_hand", "event": "handed_out" }] },
        "clear_the_way": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:cart", "in": "here",
            "anchor": "me", "order": "nearest", "rank": 1 } } },
          "effects": [{ "change": "reparent", "what": { "arg": "item" }, "into": "hook_1", "event": "cleared" },
            { "change": "set", "field": "left", "by": 1, "event": "given_back" }] } } }"#;
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    let kind = all.iter_mut().find(|(k, _)| k == PEGS).expect("the hooks");
    kind.1 = parse(stand).unwrap();
    Json::Obj(all)
}

/// The world with the stand, and the cart within reach of its first hook and of the first walker.
fn stand_world() -> Replica {
    let (on, mut cart) = create(id(161), CART, ground(), spot(-1_000_000, 3_600_000));
    if let Change::Create { fields, .. } = &mut cart {
        let row = [0, 0, 300, 300, 0, 0, 400].map(Value::Uint).to_vec();
        let solids = Value::Array(vec![Value::Array(row)]);
        fields.insert(sim::ground::scene::F_SOLIDS, solids);
    }
    laid_out(false, &[], vec![(on, cart)])
}

fn served(made: &Replica, store: &Mem) -> Laid {
    let kinds = stand_kinds();
    Laid::edited(made.frozen(), store.clone(), town, kinds, None)
}

/// How many tickets the stand has left, 5 when none was handed out.
fn left(w: &Laid) -> i64 {
    let r = w.now();
    let t = r.tree();
    let stand = t.handle(pegs()).and_then(|h| t.node(h)).expect("the stand");
    let has = stand.fields().get(&LEFT).and_then(replica::sky::as_int);
    has.unwrap_or(5)
}

/// The tick in which the second walker, who asks for a ticket at tick 1, has it.
fn handed_out() -> i64 {
    let w = served(&stand_world(), &Mem::with(Vec::new()));
    let ask = intent_bytes(w2(), 1, "test:take_a_ticket", Some(pegs()), none());
    let got = sent_at(&w, 1, ask);
    let at = (2..600).find(|t| {
        ran_to(&w, *t);
        left(&w) == 4
    });
    let at = at.expect("a ticket handed out");
    // (the answer goes out after the tick that wrote it)
    ran_to(&w, at + 10);
    assert_eq!(last_word(&got), Ok(()));
    w.run.stop();
    at
}

/// One Soul takes a ticket as another clears a cart out of the way and gives a ticket for it: that act waits for the
/// walkers' maps, and whichever is written first, both counts stand.
#[test]
fn i10484_two_who_change_one_count_at_once_both_count() {
    let lands = handed_out();
    let mut told = Vec::new();
    for at in lands - 5..=lands + 1 {
        let w = served(&stand_world(), &Mem::with(Vec::new()));
        let ask = intent_bytes(w2(), 1, "test:take_a_ticket", Some(pegs()), none());
        let taken = sent_at(&w, 1, ask);
        let ask = intent_bytes(w1(), 1, "test:clear_the_way", Some(pegs()), none());
        let cleared = sent_at(&w, at, ask);
        ran_to(&w, lands + 40);
        let said = [last_word(&taken), last_word(&cleared)];
        let there = parent(&w.now(), id(161));
        let has = left(&w);
        w.run.stop();
        println!("#10484 cleared at {at}, a ticket at {lands}: {said:?}, {has} left");
        told.push((at, said, there, has));
    }
    for (at, said, there, has) in told {
        assert_eq!(said, [Ok(()), Ok(())], "{at}");
        assert_eq!(there, (Some(pegs()), Some(1)), "{at}: the cart hangs");
        assert_eq!(has, 5, "{at}: one taken, one given");
    }
}
