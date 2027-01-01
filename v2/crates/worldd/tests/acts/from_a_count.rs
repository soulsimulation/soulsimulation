//! #10388: an act that gives a Soul a place on a thing and takes one from the thing's count into its hand holds only that
//! place while it walks up, on a served world (lockstep, 50 ms a tick). The count is asked again as its walk ends and in
//! the tick it takes: nobody is kept from the thing by one still on its way, and nobody takes one that is not there. At
//! the shared meal (content's own) the diners sit down while the cook walks to its place and ladle; at a counter of eight
//! seats that hands each who sits down one thing, six come at once. #12207: so do those who take no place there but join
//! something, and get one of a count with it.
//! `cargo test -p worldd --test acts from_a_count -- --nocapture`.
use super::table_leave::{Game, One, band, band_at, member};
use super::*;

/// The shared meal: the cook's place at the pot (1), and the diners' west (2 to 4) and east (5 to 7).
const MEAL: One = One {
    entry: include_str!("../../../../../content/kinds/food/shared_meal.json"),
    kind: "eden:shared_meal",
    swaps: &[],
    places: &[
        (1, [0, 0, -1450], [0, -1450]),
        (2, [-720, 460, -400], [-1300, -400]),
        (3, [-720, 460, 300], [-1300, 300]),
        (4, [-720, 460, 1000], [-1300, 1000]),
        (5, [720, 460, -400], [1300, -400]),
        (6, [720, 460, 300], [1300, 300]),
        (7, [720, 460, 1000], [1300, 1000]),
    ],
};

/// Eden's toast, whose guests are walked to the tray and stand round it, each with a glass off it: it has no places.
const TOAST: One = One {
    entry: include_str!("../../../../../content/kinds/celebration/toast.json"),
    kind: "eden:toast",
    swaps: &[],
    places: &[],
};

/// The counter's count, and what it is built with.
const LEFT: u64 = 28;
const FULL: i64 = 6;
/// Between two of the counter's seats, in mm.
const APART: i64 = 700;

/// Seat `k` of the counter (0 to 7), in mm along it.
fn along(k: i64) -> i64 {
    k * APART - 2_450
}

/// The counter: eight seats in a row, and `left` things to hand out, one to each who sits down or joins the round before it.
fn counter(left: i64) -> One {
    counter_that_asks(left, true)
}

/// The counter, its `sit` with or without its need of one that is left.
fn counter_that_asks(left: i64, asks: bool) -> One {
    let need = match asks {
        true => r#"{ "need": "state", "field": "ladles", "at_least": 1, "says": "none_left" }, "#,
        false => "",
    };
    let each = |f: &dyn Fn(i64) -> String| (0..8).map(f).collect::<Vec<_>>().join(", ");
    let points = each(&|k| {
        format!(
            r#""by_{k}": {{ "role": "stand", "at_mm": [{}, 0, 600] }}"#,
            along(k)
        )
    });
    let slots = each(&|k| {
        format!(
            r#""seat_{k}": {{ "admits": "body", "posture": "sit", "most": 1, "at_mm": [{}, 460, 0], "stand": "by_{k}" }}"#,
            along(k)
        )
    });
    let entry = format!(
        r#"{{ "format": "souls-entry/1", "kind": "eden:counter", "owner": "thing",
      "state": {{ "ladles": {{ "n": {LEFT}, "type": "int", "unit": "count", "default": {left}, "min": 0, "max": {FULL}, "audience": {{ "rule": "everyone" }} }} }},
      "points": {{ {points} }}, "slots": {{ {slots} }}, "geometry": {{ "bounds_mm": [5600, 900, 600] }},
      "links": {{ "in_round": {{ "n": 1, "from": "body", "most": 20, "audience": {{ "rule": "everyone" }} }} }},
      "roles": {{ "in_round": {{ "need": "optional", "open": true, "places": {{ "in": "here", "within_mm": 2000 }} }} }},
      "forms": {{ "join": {{ "who": "anyone", "starts": "act", "needs": [{need}{{ "need": "hand", "free": true }}], "steps": [],
        "effects": [
          {{ "change": "link", "link": "in_round", "from": "actor", "event": "joined" }},
          {{ "change": "set", "field": "ladles", "by": -1, "event": "handed_out" }},
          {{ "change": "create", "kind": "eden:ladle", "into": "actor_hand", "event": "handed_out" }}] }},
        "leave": {{ "who": {{ "link": "in_round" }}, "starts": "act", "needs": [], "steps": [],
        "effects": [
          {{ "change": "unlink", "link": "in_round", "from": "actor", "event": "left_the_round" }},
          {{ "change": "transfer", "field": "ladles", "from": {{ "held": "eden:ladle" }}, "into": "this", "amount": "room", "event": "gave_back" }},
          {{ "change": "remove", "what": {{ "held": "eden:ladle" }}, "event": "gave_back" }}] }},
        "sit": {{ "who": "anyone", "starts": "act",
        "takes": {{ "seat": {{ "type": "slot", "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
        "needs": [{need}{{ "need": "slot_free", "slot": {{ "arg": "seat" }} }}],
        "steps": [{{ "step": "walk_to", "point": {{ "arg": "seat" }} }}, {{ "step": "sit", "slot": {{ "arg": "seat" }} }}],
        "effects": [
          {{ "change": "reparent", "what": "actor", "into": {{ "arg": "seat" }}, "event": "sat_down" }},
          {{ "change": "set", "field": "ladles", "by": -1, "event": "handed_out" }},
          {{ "change": "create", "kind": "eden:ladle", "into": "actor_hand", "event": "handed_out" }}] }},
        "fill": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{{ "change": "set", "field": "ladles", "by": 3, "event": "filled" }}] }} }},
      "text": {{ "none_left": "none is left to hand out" }} }}"#
    );
    let places: Vec<_> = (0..8)
        .map(|k| (k as u64 + 1, [along(k), 460, 0], [along(k), 600]))
        .collect();
    One {
        entry: Box::leak(entry.into_boxed_str()),
        kind: "eden:counter",
        swaps: &[],
        places: Box::leak(places.into_boxed_slice()),
    }
}

/// `z` metres off the counter, before its seat `k`.
fn before(k: i64, z: i64) -> Vec3 {
    let b = band_at();
    Vec3::new(b.x + along(k) * 1_000, 0, b.z + z * 1_000_000)
}

fn left(r: &Replica) -> Option<Value> {
    count(r, LEFT)
}

/// Field `n` of the thing.
fn count(r: &Replica, n: u64) -> Option<Value> {
    let t = r.tree();
    let node = t.handle(band()).and_then(|h| t.node(h))?;
    node.fields().get(&n).cloned()
}

/// How many things of the kind the counter hands out `k` holds.
fn holds(r: &Replica, k: usize) -> usize {
    held_of(r, k, "eden:ladle")
}

/// How many things of kind `kind` `k` holds.
fn held_of(r: &Replica, k: usize, kind: &str) -> usize {
    let t = r.tree();
    let kind = fullname(kind);
    let body = t.handle(member(k)).expect("the body");
    let held = t.children(body).unwrap_or(&[]).iter();
    held.filter_map(|c| t.node(*c))
        .filter(|n| n.kind().as_str() == kind)
        .count()
}

fn sits(r: &Replica, k: usize) -> bool {
    parent(r, member(k)).0 == Some(band())
}

type Said = Result<Vec<u64>, String>;

/// `verb` at the thing by each of `who` in one tick, the world run until all are over: their answers in the order the
/// world gave them, and it as it is then.
fn at_once(g: &mut Game, who: std::ops::Range<usize>, verb: &str) -> (Vec<Said>, Replica) {
    let sent = who
        .map(|k| (k, verb, Some(band()), BTreeMap::new()))
        .collect();
    let a = g.all_said(sent, 500);
    println!("#10388 {verb}: {a:?}");
    (a, g.now())
}

/// The diners ask while the cook, who takes the ladle from the table's count with its place, is still 12 m off. Before,
/// the whole table was the cook's until it stood at the pot: each of them was refused `thing-reserved`.
#[test]
fn i10388_diners_sit_down_while_the_cook_is_on_its_way() {
    let b = band_at();
    let mut starts = vec![Vec3::new(b.x, 0, b.z - 13_500_000)];
    for z in [-400_000, 300_000, 1_000_000] {
        starts.push(Vec3::new(b.x - 3_000_000, 0, b.z + z));
        starts.push(Vec3::new(b.x + 3_000_000, 0, b.z + z));
    }
    let mut g = Game::with_one(MEAL, starts);
    let cook = g.sent_to(0, "test:join_cook", Some(band()), BTreeMap::new(), 5);
    let (a, r) = at_once(&mut g, 1..7, "test:join_diner");
    assert!(
        a.len() == 6 && a.iter().all(Result::is_ok),
        "all sit: {a:?}"
    );
    assert!(
        (1..7).all(|k| sits(&r, k) && held_of(&r, k, "eden:spoon") == 1),
        "each in a place, with a spoon"
    );
    let cook = cook();
    println!("#10388 the cook: {cook:?}");
    assert_eq!(cook, vec![Ok(())], "and the cook takes its place");
    assert!(
        sits(&r, 0) && holds(&r, 0) == 1,
        "at the pot with its ladle"
    );
    let last = |ty: &str, k: usize| g.when(|r| link_of(r, band(), ty, member(k)).is_some());
    let seated = (1..7).map(|k| last(":diner", k)).min();
    assert!(seated < Some(last(":cook", 0)), "some before it was there");
    g.world.stop();
}

/// Six set off in one tick for a counter with six to hand out: none waits for another, each has a seat and one thing.
#[test]
fn i10388_six_who_come_at_once_each_get_one_of_six() {
    let mut g = Game::with_one(counter(6), (0..6).map(|k| before(k, 6)).collect());
    let (a, r) = at_once(&mut g, 0..6, "test:sit");
    assert!(a.len() == 6 && a.iter().all(Result::is_ok), "{a:?}");
    assert!((0..6).all(|k| sits(&r, k) && holds(&r, k) == 1), "one each");
    assert_eq!(left(&r), Some(Value::Uint(0)), "and none left");
    g.world.stop();
}

/// Seven for six: six get one, and the seventh is told why and what next, stands, and holds nothing.
#[test]
fn i10388_the_seventh_who_comes_for_six_is_told_and_holds_nothing() {
    let mut g = Game::with_one(counter(6), (0..7).map(|k| before(k, 6)).collect());
    let (a, r) = at_once(&mut g, 0..7, "test:sit");
    one_is_told(&a, 6);
    let got = |r: &Replica| (0..7).filter(|k| holds(r, *k) == 1).count();
    assert_eq!(got(&r), 6, "six things in six hands");
    assert!(
        (0..7).all(|k| sits(&r, k) == (holds(&r, k) == 1)),
        "a seat with each"
    );
    assert_eq!(left(&r), Some(Value::Uint(0)));
    g.world.stop();
}

/// Two walk the same way to a counter with one left, so they get there in one tick: one has it, and the other is told as
/// it would have taken it.
#[test]
fn i10388_of_two_at_the_last_one_in_one_tick_one_gets_it_and_the_other_is_told() {
    let mut g = Game::with_one(counter(1), vec![before(0, 6), before(7, 6)]);
    let (a, r) = at_once(&mut g, 0..2, "test:sit");
    let why = one_is_told(&a, 1);
    assert!(why.contains("it changed before you were done"), "{why}");
    assert_eq!(holds(&r, 0) + holds(&r, 1), 1, "one thing made");
    assert!(
        (0..2).all(|k| sits(&r, k) == (holds(&r, k) == 1)),
        "a seat with it"
    );
    assert_eq!(left(&r), Some(Value::Uint(0)), "counted once");
    g.world.stop();
}

/// A counter whose `sit` takes from the count and needs nothing of it could tell nobody that none is left: whoever goes
/// there holds the whole of it, as before, and the other of two at the last one is told to wait, stands, and holds nothing.
#[test]
fn i10388_at_a_counter_that_needs_nothing_of_its_count_one_goes_at_a_time() {
    let one = counter_that_asks(1, false);
    let mut g = Game::with_one(one, vec![before(0, 6), before(7, 6)]);
    let (a, r) = at_once(&mut g, 0..2, "test:sit");
    assert_eq!(a.iter().filter(|x| x.is_ok()).count(), 1, "{a:?}");
    let no: Vec<_> = a.iter().filter_map(|x| x.as_ref().err()).collect();
    assert!(no[0].starts_with("thing-reserved"), "{no:?}");
    assert_eq!(holds(&r, 0) + holds(&r, 1), 1, "one thing made");
    assert!(
        (0..2).all(|k| sits(&r, k) == (holds(&r, k) == 1)),
        "a seat with it"
    );
    g.world.stop();
}

/// The count is filled again while one who takes from it is on its way: neither keeps the other off, and the walker finds
/// what was added.
#[test]
fn i10388_a_count_is_filled_while_one_who_takes_from_it_is_on_its_way() {
    let mut g = Game::with_one(counter(1), vec![before(0, 6), before(7, 6)]);
    let walker = g.sent_to(0, "test:sit", Some(band()), BTreeMap::new(), 5);
    let (a, r) = at_once(&mut g, 1..2, "test:fill");
    assert!(a.len() == 1 && a[0].is_ok(), "filled: {a:?}");
    assert_eq!(walker(), vec![Ok(())], "the walker sits");
    assert!(sits(&r, 0) && holds(&r, 0) == 1, "with one in its hand");
    assert_eq!(left(&r), Some(Value::Uint(3)), "one and three, less one");
    g.world.stop();
}

/// Of `a`, `ok` were done, and one was refused for the count: its words.
fn one_is_told(a: &[Said], ok: usize) -> String {
    assert_eq!(a.iter().filter(|x| x.is_ok()).count(), ok, "{a:?}");
    let no: Vec<_> = a.iter().filter_map(|x| x.as_ref().err()).collect();
    assert_eq!(no.len(), 1, "{a:?}");
    assert!(no[0].contains("none is left to hand out; next: "), "{no:?}");
    no[0].clone()
}

/// #12207: seven join the round in one tick, from 6 m off, and there are six to hand out: nobody's way there keeps another
/// from joining, six are in it with one each, and the seventh is told why, is not in it and holds nothing.
#[test]
fn i12207_of_seven_who_join_at_once_six_get_one_of_six_and_the_seventh_is_told() {
    let mut g = Game::with_one(counter(6), (0..7).map(|k| before(k, 6)).collect());
    let (a, r) = at_once(&mut g, 0..7, "test:join");
    one_is_told(&a, 6);
    let is_in = |k: usize| link_of(&r, band(), "in_round", member(k)).is_some();
    assert_eq!((0..7).filter(|k| is_in(*k)).count(), 6, "six in the round");
    assert!(
        (0..7).all(|k| is_in(k) == (holds(&r, k) == 1)),
        "one thing in the hand of each who is in it"
    );
    assert_eq!(left(&r), Some(Value::Uint(0)), "and none left");
    g.world.stop();
}

/// The same where the act asks nothing of the count: nobody could be told that none is left, so one goes at a time.
#[test]
fn i12207_where_the_count_is_not_asked_one_joins_at_a_time() {
    let one = counter_that_asks(1, false);
    let mut g = Game::with_one(one, vec![before(0, 6), before(7, 6)]);
    let (a, r) = at_once(&mut g, 0..2, "test:join");
    assert_eq!(a.iter().filter(|x| x.is_ok()).count(), 1, "{a:?}");
    let no: Vec<_> = a.iter().filter_map(|x| x.as_ref().err()).collect();
    assert!(no[0].starts_with("thing-reserved"), "{no:?}");
    assert_eq!(holds(&r, 0) + holds(&r, 1), 1, "one thing made");
    g.world.stop();
}

/// One leaves the round while another is on its way to it: the leave is done at once, and what the leaver held is back in
/// the thing's count (`stock`: its field, and what it began with) before the walker is there, who still gets its own.
fn one_leaves_while_another_walks_up(
    one: One,
    [join, leave]: [&str; 2],
    (lent, link): (&str, &str),
    (field, stock): (u64, u64),
) {
    let mut g = Game::with_one(one, vec![before(3, 2), before(4, 9)]);
    let (first, r) = at_once(&mut g, 0..1, join);
    assert!(first[0].is_ok() && held_of(&r, 0, lent) == 1, "{first:?}");
    assert_eq!(count(&r, field), Some(Value::Uint(stock - 1)), "one lent");
    let walker = g.sent_to(1, join, Some(band()), BTreeMap::new(), 20);
    let sent = vec![(0, leave, Some(band()), BTreeMap::new())];
    let (said, r) = (g.all_said(sent, 10), g.now());
    println!("#12207 {leave} while another walks up: {said:?}");
    assert!(said.len() == 1 && said[0].is_ok(), "out at once: {said:?}");
    let is_in = |r: &Replica, k: usize| link_of(r, band(), link, member(k)).is_some();
    assert!(
        !is_in(&r, 0) && held_of(&r, 0, lent) == 0,
        "and holds nothing"
    );
    assert_eq!(count(&r, field), Some(Value::Uint(stock)), "it is back");
    assert!(
        walker().is_empty() && !is_in(&r, 1),
        "the other still walks"
    );
    g.all_said(Vec::new(), 500);
    let r = g.now();
    assert!(
        is_in(&r, 1) && held_of(&r, 1, lent) == 1,
        "and gets its own"
    );
    g.world.stop();
}

/// #12207: a leave is always accepted, also of a role with no place: from a counter's round, and from Eden's toast.
#[test]
fn i12207_one_leaves_while_another_is_on_its_way_to_the_count() {
    let verbs = ["test:join", "test:leave"];
    let lent = ("eden:ladle", ":in_round");
    one_leaves_while_another_walks_up(counter(2), verbs, lent, (LEFT, 2));
    let verbs = ["test:join_guest", "test:leave_guest"];
    one_leaves_while_another_walks_up(TOAST, verbs, ("eden:glass", ":guest"), (29, 30));
}

/// #8136: a few steps off, beyond the reach, and back.
#[path = "coming_and_going.rs"]
mod coming_and_going;
