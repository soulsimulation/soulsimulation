//! A stock that refills never stays empty (`worldd::refill`), on a served world (lockstep, 50 ms a tick): its refill
//! begins without an act where no act could begin it. The thing is a ticket stand: a roll of tickets, each handed out
//! with the place beside the stand, whose refill asks that few are left, and paper cups, whose refill asks nothing.
//! `cargo test -p worldd --test acts refilled -- --nocapture`.
use super::*;

/// The stand's tickets and cups.
const LEFT: u64 = 29;
const CUPS: u64 = 30;
/// How long a refill takes, in ticks (5 s).
const REFILL: i64 = 100;

/// [`with_these`], the hooks being the ticket stand.
fn stand_kinds() -> Json {
    let stand = r#"{ "format": "souls-entry/1", "kind": "test:pegs", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 },
        "by": { "role": "stand", "at_mm": [1500, 0, 600] } },
      "slots": { "hook_1": { "admits": "thing", "most": 1, "at_mm": [-300, 1200, 0], "stand": "front" },
        "hook_2": { "admits": "thing", "most": 1, "at_mm": [300, 1200, 0], "stand": "front" },
        "nook": { "admits": "body", "most": 1, "at_mm": [1500, 0, 0], "stand": "by" } },
      "state": {
        "left": { "n": 29, "type": "int", "unit": "count", "default": 5, "min": 0, "max": 9, "audience": { "rule": "everyone" } },
        "cups": { "n": 30, "type": "int", "unit": "count", "default": 3, "min": 0, "max": 3, "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [1000, 1400, 100] },
      "forms": {
        "take_a_ticket": { "who": "anyone", "starts": "act",
          "takes": { "place": { "type": "slot",
            "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 } } },
          "needs": [{ "need": "state", "field": "left", "at_least": 1 }, { "need": "slot_free", "slot": { "arg": "place" } }],
          "steps": [{ "step": "walk_to", "point": { "arg": "place" } }],
          "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "place" }, "event": "stood_by" },
            { "change": "set", "field": "left", "by": -1, "event": "handed_out" },
            { "change": "create", "kind": "test:tag", "into": "actor_hand", "event": "handed_out" },
            { "change": "timer", "form": "new_roll", "after_us": 5000000, "keep_pending": true, "event": "roll_due" }] },
        "new_roll": { "who": "world", "starts": "timer", "steps": [],
          "needs": [{ "need": "state", "field": "left", "at_most": 1, "says": "enough" }],
          "effects": [{ "change": "set", "field": "left", "by": 4, "event": "rolled" }] },
        "take_a_cup": { "who": "anyone", "starts": "act", "steps": [],
          "needs": [{ "need": "state", "field": "cups", "at_least": 1 }],
          "effects": [{ "change": "set", "field": "cups", "by": -1, "event": "took" },
            { "change": "timer", "form": "new_cups", "after_us": 5000000, "event": "cups_due" }] },
        "new_cups": { "who": "world", "starts": "timer", "needs": [], "steps": [],
          "effects": [{ "change": "set", "field": "cups", "to": 3, "event": "stacked" }] } },
      "text": { "enough": "enough are left" } }"#;
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    let kind = all.iter_mut().find(|(k, _)| k == PEGS).expect("the hooks");
    kind.1 = parse(stand).unwrap();
    Json::Obj(all)
}

/// The world with the stand holding `fields`.
fn stand_world(fields: &[(u64, u64)]) -> Replica {
    let mut made = laid_out(false, &[], Vec::new());
    if fields.is_empty() {
        return made;
    }
    let set = |&(field, to): &(u64, u64)| ChangeRec {
        change: Change::Set {
            node: pegs(),
            field,
            to: Value::Uint(to),
            by: None,
        },
        rest: Rest::new(),
    };
    let held = Effect {
        envelope: Envelope {
            sequence: made.version(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: pegs(),
        },
        body: Body::Changes(fields.iter().map(set).collect()),
        events: None,
        rest: Rest::new(),
    };
    sim::commit::write(&mut made, &[held]).expect("written");
    made
}

const CREATOR: u64 = 99;

fn served(made: &Replica, store: &Mem) -> Laid {
    let kinds = stand_kinds();
    Laid::edited(made.frozen(), store.clone(), town, kinds, Some(id(CREATOR)))
}

/// What the stand has left of `field`, `default` when it was never written.
fn left(w: &Laid, field: u64, default: i64) -> i64 {
    let r = w.now();
    let t = r.tree();
    let stand = t.handle(pegs()).and_then(|h| t.node(h)).expect("the stand");
    let has = stand.fields().get(&field).and_then(replica::sky::as_int);
    has.unwrap_or(default)
}

/// The timers pending on the stand.
fn pending(w: &Laid) -> usize {
    w.now().tree().timers_on(pegs()).count()
}

/// The creator's `sequence`th edit, sent for tick `at`: the stand's `field` set to `to`.
fn edits(
    w: &Laid,
    sequence: u64,
    field: u64,
    to: u64,
    at: i64,
) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let set = replica::edit::Op::Set {
        node: replica::edit::Ref::Node(pegs()),
        field,
        to: Value::Uint(to),
    };
    let asked = replica::edit::wire::parameters(&[set]);
    creator_asks(w, (id(CREATOR), sequence), asked, at)
}

/// A stock that nobody can take from any more fills again however it came to be empty: by an edit, also when the world is
/// started again before the refill is due, or by an undo; and one that still has enough is left alone.
#[test]
fn i10483_a_stock_refills_however_it_came_to_be_low() {
    let store = Mem::with(Vec::new());
    let made = stand_world(&[]);
    let w = served(&made, &store);
    ran_to(&w, 10);
    assert_eq!(pending(&w), 0, "full: nothing to refill");
    let emptied = edits(&w, 1, LEFT, 0, 11);
    ran_to(&w, 14);
    assert_eq!(last_word(&emptied), Ok(()));
    assert_eq!(
        (left(&w, LEFT, 5), pending(&w)),
        (0, 1),
        "its refill is set"
    );
    w.run.stop();

    let w = served(&made, &store);
    ran_to(&w, 20 + REFILL);
    assert_eq!((left(&w, LEFT, 5), pending(&w)), (4, 0), "over a restart");
    // Emptied, and full again by the creator before the refill is due: that one is refused, and nothing is set.
    let first = edits(&w, 2, LEFT, 0, 130);
    ran_to(&w, 140);
    let second = edits(&w, 3, LEFT, 8, 141);
    ran_to(&w, 150 + REFILL);
    assert_eq!([last_word(&first), last_word(&second)], [Ok(()), Ok(())]);
    assert_eq!((left(&w, LEFT, 5), pending(&w)), (8, 0), "enough is left");
    let undo = replica::edit::wire::parameters_of(&replica::edit::wire::Asked::Undo);
    let undone = creator_asks(&w, (id(CREATOR), 4), undo, 260);
    ran_to(&w, 265);
    assert_eq!(last_word(&undone), Ok(()));
    assert_eq!((left(&w, LEFT, 5), pending(&w)), (0, 1), "low by the undo");
    ran_to(&w, 270 + REFILL);
    assert_eq!((left(&w, LEFT, 5), pending(&w)), (4, 0), "after the undo");
    w.run.stop();
}

/// A world that already holds a stock nobody can take from, with no refill on its way, fills it from its start; one whose
/// refill asks nothing is left as it is while something is left of it, and filled once nothing is.
#[test]
fn i10483_a_world_that_holds_a_low_stock_fills_it() {
    let store = Mem::with(Vec::new());
    let made = stand_world(&[(LEFT, 0), (CUPS, 1)]);
    assert_eq!(made.tree().timers().len(), 0);
    let w = served(&made, &store);
    ran_to(&w, 5);
    assert_eq!(pending(&w), 1, "the tickets' is set");
    ran_to(&w, 10 + REFILL);
    let has = (left(&w, LEFT, 5), left(&w, CUPS, 3), pending(&w));
    assert_eq!(has, (4, 1, 0), "the cup stays");
    // An act that takes sets its own, one, and it is as late as the act says.
    let mut w = w;
    w.one(120, 125, w1(), "test:take_a_cup", pegs(), none())
        .expect("a cup taken");
    assert_eq!((left(&w, CUPS, 3), pending(&w)), (0, 1));
    ran_to(&w, 125 + REFILL);
    assert_eq!((left(&w, CUPS, 3), pending(&w)), (3, 0));
    // Emptied by the creator, with nobody to take one: the world sets it.
    let emptied = edits(&w, 1, CUPS, 0, 240);
    ran_to(&w, 245);
    assert_eq!(last_word(&emptied), Ok(()));
    assert_eq!((left(&w, CUPS, 3), pending(&w)), (0, 1));
    ran_to(&w, 250 + REFILL);
    assert_eq!((left(&w, CUPS, 3), pending(&w)), (3, 0));
    w.run.stop();
}
