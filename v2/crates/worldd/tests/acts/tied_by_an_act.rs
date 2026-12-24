//! #9211: a thing tied to another by an act, on a served world (lockstep, 50 ms a tick). Two kinds of these tests' own, so
//! nothing here is one family's: a sign that has a level of its own or follows another thing, never both, and a gate that
//! opens only while the thing it listens to has one card down (the card table's pile). What they follow is the card table, a
//! loose hand of its cards, a cup in another's hand, another sign or gate, or a thing in a closed container. The tie is
//! the thing's own, made and taken down by its forms; it clears what the kind says in the same entry, holds over a
//! restart, and never leads to a body, to the thing itself, to one that is gone or to one the asker may not see.
//! `cargo test -p worldd --test acts tied_by_an_act -- --nocapture`.
use super::table_leave::{
    Game, One, band, band_at, loose_hand, member, question_stand, second_band, start_of, table_at,
};
use super::*;

const SIGN: One = One {
    entry: r#"{ "format": "souls-entry/1", "kind": "eden:a_sign", "owner": "thing",
      "state": {
        "level": { "n": 28, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9, "audience": { "rule": "everyone" } } },
      "links": { "follows": { "n": 1, "from": "thing", "most": 1, "clears": ["level"], "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [600, 1200, 60] },
      "forms": {
        "raise": { "who": "anyone", "starts": "act", "steps": [],
          "needs": [{ "need": "unlinked", "link": "follows", "side": "own" }],
          "effects": [{ "change": "set", "field": "level", "to": 3, "event": "raised" }] },
        "follow": { "who": "anyone", "starts": "act", "steps": [], "takes": { "source": { "type": "thing" } },
          "needs": [{ "need": "unlinked", "link": "follows", "side": "own" }],
          "effects": [{ "change": "link", "link": "follows", "from": { "arg": "source" }, "event": "followed" }] },
        "follow_any": { "who": "anyone", "starts": "act", "steps": [], "takes": { "source": { "type": "thing" } }, "needs": [],
          "effects": [{ "change": "link", "link": "follows", "from": { "arg": "source" }, "event": "followed" }] },
        "follow_slowly": { "who": "anyone", "starts": "act", "steps": [{ "step": "wait", "us": 1000000 }],
          "takes": { "source": { "type": "thing" } }, "needs": [],
          "effects": [{ "change": "link", "link": "follows", "from": { "arg": "source" }, "event": "followed" }] },
        "shut_away": { "who": "anyone", "starts": "act", "steps": [], "needs": [],
          "takes": { "into": { "type": "slot", "select": { "of": "free_slots", "kind": "test:locker", "in": "here",
            "anchor": "me", "order": "nearest", "rank": 1 } } },
          "effects": [{ "change": "reparent", "what": "this", "into": { "arg": "into" }, "event": "shut" }] },
        "discard": { "who": "anyone", "starts": "act", "steps": [], "needs": [],
          "effects": [{ "change": "remove", "what": "this", "event": "discarded" }] },
        "unfollow": { "who": "anyone", "starts": "act", "steps": [],
          "needs": [{ "need": "linked", "link": "follows", "side": "own" }],
          "effects": [{ "change": "unlink", "link": "follows", "from": "all", "event": "unfollowed" }] } },
      "text": { "card": "A sign: it has a level of its own, or follows another thing." }, "card": { "text": "card" } }"#,
    kind: "eden:a_sign",
    swaps: &[],
    places: &[],
};

const GATE: One = One {
    entry: r#"{ "format": "souls-entry/1", "kind": "eden:a_gate", "owner": "thing",
      "state": { "open": { "n": 28, "type": "bool", "default": false, "audience": { "rule": "everyone" } } },
      "links": { "listens": { "n": 1, "from": "thing", "most": 1, "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [1200, 1100, 80] },
      "forms": {
        "open": { "who": "anyone", "starts": "act", "steps": [],
          "needs": [{ "need": "state", "link": "listens", "field": "pile", "is": 1 }],
          "effects": [{ "change": "set", "field": "open", "to": true, "event": "opened" }] },
        "listen_to": { "who": "anyone", "starts": "act", "steps": [], "takes": { "source": { "type": "thing" } },
          "needs": [{ "need": "unlinked", "link": "listens", "side": "own" }],
          "effects": [{ "change": "link", "link": "listens", "from": { "arg": "source" }, "event": "listened" }] } },
      "text": { "card": "A gate that opens when what it listens to has one card down." }, "card": { "text": "card" } }"#,
    kind: "eden:a_gate",
    swaps: &[],
    places: &[],
};

/// Each thing's one field.
const OWN: u64 = 28;

fn at_the_table() -> Vec<Vec3> {
    vec![start_of(0), start_of(1), start_of(2)]
}

/// The thing an act names, as an intent carries it.
fn source(of: Id) -> BTreeMap<u64, Value> {
    let named = vec![Value::Bytes(b"source".to_vec()), of.to_value()];
    BTreeMap::from([(1, Value::Array(vec![Value::Array(named)]))])
}

/// The links the thing `node` made, each to what and of which type.
fn ties(r: &Replica, node: Id) -> Vec<(Id, String)> {
    let t = r.tree();
    t.links_at(node)
        .iter()
        .filter_map(|e| {
            let (ty, ends, owner, _) = t.link(e.link)?;
            let own = match owner {
                replica::world_model::End::First => ends[0],
                replica::world_model::End::Second => ends[1],
            };
            (own == node).then(|| (e.other, ty.as_str().to_owned()))
        })
        .filter(|(_, ty)| ty.ends_with(":follows") || ty.ends_with(":listens"))
        .collect()
}

fn there(r: &Replica, node: Id) -> bool {
    r.tree().handle(node).is_some()
}

fn own(r: &Replica) -> Option<Value> {
    let t = r.tree();
    let node = t.handle(band()).and_then(|h| t.node(h))?;
    node.fields().get(&OWN).cloned()
}

/// `k`'s act `verb` at the sign or the gate, with what it names: its one answer, a refusal with its words.
fn act(g: &mut Game, k: usize, verb: &str, of: Option<Id>) -> Result<(), String> {
    act_at(g, k, band(), verb, of)
}

/// [`act`], at `on`.
fn act_at(g: &mut Game, k: usize, on: Id, verb: &str, of: Option<Id>) -> Result<(), String> {
    let args = of.map(source).unwrap_or_default();
    let said = g.all_said(vec![(k, verb, Some(on), args)], 5);
    println!("#9211 {k} {verb} {of:?}: {said:?}");
    said[0].clone().map(|_| ())
}

fn refused(answer: Result<(), String>, reason: &str, words: &str) -> String {
    let why = answer.expect_err(reason);
    assert!(why.starts_with(&format!("{reason}: ")), "{reason}: {why}");
    assert!(why.contains(words), "{words}: {why}");
    why
}

/// One Soul gives the sign a level, then has it follow the table: the tie is the sign's own and its level is back at its
/// default in the same entry. While it follows, it takes no level and no second tie, from anybody, also after a restart.
/// Another Soul has it stop, and it has a level of its own again.
#[test]
fn i9211_a_sign_follows_the_thing_an_act_names_and_says_its_own_again_after() {
    let mut g = Game::with_one(SIGN, at_the_table());
    act(&mut g, 0, "test:raise", None).expect("its own level");
    assert_eq!(own(&g.now()), Some(Value::Uint(3)));
    act(&mut g, 0, "test:follow", Some(wheel())).expect("tied");
    let tied = vec![(wheel(), "test:follows".to_owned())];
    assert_eq!(ties(&g.now(), band()), tied);
    assert_eq!(own(&g.now()), Some(Value::Uint(0)), "cleared");
    let both = g.after_each_part(|r| (ties(r, band()).len(), own(r)));
    assert!(
        !both.contains(&(1, Some(Value::Uint(3)))),
        "never both, at no moment: {both:?}"
    );
    let mut g = g.reopen();
    assert_eq!(ties(&g.now(), band()), tied, "after a restart");
    for k in [0, 1] {
        let own_level = act(&mut g, k, "test:raise", None);
        refused(own_level, "already_linked", "already tied to");
        let second = act(&mut g, k, "test:follow", Some(loose_hand()));
        refused(second, "already_linked", "already tied to");
    }
    // With no need of its own the act is refused as it lands: a second tie, and the same one again.
    let full = act(&mut g, 1, "test:follow_any", Some(loose_hand()));
    refused(full, "link-full", "");
    let same = act(&mut g, 1, "test:follow_any", Some(wheel()));
    refused(same, "already_linked", "");
    assert_eq!(ties(&g.now(), band()), tied);
    assert_eq!(own(&g.now()), Some(Value::Uint(0)));
    act(&mut g, 1, "test:unfollow", None).expect("another Soul has it stop");
    assert_eq!(ties(&g.now(), band()), vec![]);
    refused(
        act(&mut g, 1, "test:unfollow", None),
        "not_linked",
        "it has no follows yet",
    );
    act(&mut g, 1, "test:raise", None).expect("its own again");
    assert_eq!(own(&g.now()), Some(Value::Uint(3)));
}

/// Two Souls have it follow two things in one tick: one tie, and the other is told why.
#[test]
fn i9211_two_who_tie_a_sign_in_one_tick_leave_one_tie() {
    let mut g = Game::with_one(SIGN, at_the_table());
    let follow = |k, of| (k, "test:follow", Some(band()), source(of));
    let said = g.all_said(vec![follow(0, wheel()), follow(1, loose_hand())], 5);
    println!("#9211 two in one tick: {said:?}");
    assert_eq!(said.iter().filter(|a| a.is_ok()).count(), 1, "{said:?}");
    let most = g.after_each_part(|r| ties(r, band()).len());
    assert_eq!(most.iter().max(), Some(&1), "never two");
}

/// What it is told to follow is taken out of the world while the act runs, in the tick it lands in, and after: the sign is
/// never left tied to a thing that is gone, and it is free after. The act takes a second; the other thing goes 15 to 27
/// ticks after it was asked, so one of the runs has both in one tick.
#[test]
fn i9211_a_sign_is_never_left_tied_to_a_thing_that_is_gone() {
    let other = second_band();
    let mut tied = Vec::new();
    for late in 15..=27 {
        let mut g = Game::with_two(SIGN, at_the_table(), &[1]);
        let follow = (0, "test:follow_slowly", Some(band()), source(other));
        let goes = (1, "test:discard", Some(other), BTreeMap::new());
        let said = g.each_at(vec![(0, follow), (late, goes)], 40);
        println!("#9211 its source gone {late} ticks later: {said:?}");
        assert!(!there(&g.now(), other), "a tie holds nobody back: {late}");
        let follows: Vec<_> = said.iter().filter(|(k, _)| *k == 0).collect();
        assert_eq!(follows.len(), 1, "answered once: {late}");
        if let Err(why) = &follows[0].1 {
            assert_eq!(why, "thing-missing", "{late}");
        }
        let stray = |r: &Replica| !there(r, other) && !ties(r, band()).is_empty();
        assert!(!g.after_each_part(stray).contains(&true), "{late}");
        act(&mut g, 0, "test:raise", None).expect("free");
        act(&mut g, 0, "test:follow", Some(loose_hand())).expect("another thing");
        tied.push(follows[0].1.is_ok());
    }
    let turns = tied.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(turns, 1, "refused while it was gone, tied before: {tied:?}");
    assert_eq!((tied.first(), tied.last()), (Some(&false), Some(&true)));
}

/// What the act ties the sign to goes while the act runs: shut away in a box its Soul does not see into, or taken out of
/// the world. The act needs nothing of the sign, and is asked about the other thing as it lands all the same; the answer
/// is one, word for word, so it never tells which it was. One who sees into the box ties the sign to what went into it.
#[test]
fn i9211_a_source_gone_while_the_act_runs_is_answered_in_one_way_however_it_went() {
    let other = second_band();
    // Within an arm of the other sign, as one who puts it away is.
    let at = band_at();
    let beside = Vec3::new(at.x, 0, at.z - 3_000_000);
    let ran = |k: usize, goes: &str| {
        let mut g = Game::with_two(SIGN, vec![start_of(0), beside, start_of(2)], &[1, 2]);
        let follow = g.sent_to(k, "test:follow_slowly", Some(band()), source(other), 5);
        let gone = g.sent_to(1, goes, Some(other), BTreeMap::new(), 60);
        let (follow, gone) = (follow(), gone());
        println!("#9211 {k} ties it, {goes}: {follow:?}; {gone:?}");
        assert_eq!(follow.len(), 1, "answered once");
        (g, follow[0].clone())
    };
    let mut told = Vec::new();
    for goes in ["test:shut_away", "test:discard"] {
        let (mut g, said) = ran(0, goes);
        assert_eq!(there(&g.now(), other), goes == "test:shut_away");
        told.push(refused(said, "thing-missing", ""));
        assert_eq!(ties(&g.now(), band()), vec![], "{goes}");
        act(&mut g, 0, "test:raise", None).expect("free");
    }
    assert_eq!(told[0], told[1], "one answer");
    let (mut g, said) = ran(2, "test:shut_away");
    said.expect("it sees into the box");
    let tied = vec![(other, "test:follows".to_owned())];
    assert_eq!(ties(&g.now(), band()), tied);
    let why = refused(act(&mut g, 0, "test:raise", None), "already_linked", "tied");
    let shown = replica::world_model::show(other);
    assert!(
        !why.contains(&shown),
        "it names nothing kept from them: {why}"
    );
}

/// The Soul with the sign's source in its hand falls asleep: its body stays, the source with it, and so does the tie.
#[test]
fn i9211_a_tie_holds_while_the_one_with_its_source_in_hand_sleeps() {
    let by_the_cup = Vec3::new(table_at().x - 1_000_000, 0, table_at().z - 3_000_000);
    let starts = vec![start_of(0), by_the_cup, start_of(2)];
    let mut g = Game::with_two(SIGN, starts, &[]);
    let up = g.sent_to(1, "test:pick_it_up", Some(vessel()), BTreeMap::new(), 20);
    assert_eq!(up(), vec![Ok(())], "it has the cup");
    act(&mut g, 0, "test:follow", Some(vessel())).expect("tied");
    let tied = vec![(vessel(), "test:follows".to_owned())];
    // Four minutes: a minute and 20 s until it winds down, at most 90 s until it lies.
    let none = g.all(Vec::new(), 4_800);
    assert!(none.is_empty());
    let asleep: Vec<Id> = g.events("souls:asleep").iter().map(|e| e.0).collect();
    println!("#9211 asleep: {asleep:?}");
    assert!(asleep.contains(&member(1)), "{asleep:?}");
    let gone = g.after_each_part(|r| ties(r, band()).is_empty());
    let from = gone.iter().position(|none| !none).expect("tied once");
    assert!(!gone[from..].contains(&true), "it held all the time");
    assert_eq!(ties(&g.now(), band()), tied);
    refused(
        act(&mut g, 0, "test:raise", None),
        "already_linked",
        "already tied to",
    );
    act(&mut g, 0, "test:unfollow", None).expect("free");
    assert_eq!(ties(&g.now(), band()), vec![]);
}

/// A kind a world's own log defines with the words of a tie in it, written before a new one was asked about them: the
/// world starts on it, its act ties, and the tie is the thing's own as any other is, taken down by the kind's own act.
/// The same record sent as a new kind's is refused.
#[test]
fn i9211_a_kind_defined_earlier_with_a_tie_in_it_loads_and_its_tie_is_its_own() {
    let new = replica::kinds::defined::effect_words_checked(&parse(SIGN.entry).unwrap());
    let (name, why) = new.expect_err("a new kind has no such word yet");
    assert_eq!(name, "kind.invalid");
    assert!(why.contains("effects.0.from.arg: "), "{why}");
    let mut g = Game::with_stored(SIGN, at_the_table());
    act(&mut g, 0, "yard:raise", None).expect("its own level");
    act(&mut g, 0, "yard:follow", Some(wheel())).expect("tied");
    let tied = vec![(wheel(), "yard:follows".to_owned())];
    assert_eq!(ties(&g.now(), band()), tied);
    assert_eq!(own(&g.now()), Some(Value::Uint(0)), "cleared");
    let mut g = g.reopen();
    assert_eq!(ties(&g.now(), band()), tied, "after a restart");
    act(&mut g, 1, "yard:unfollow", None).expect("taken down");
    assert_eq!(ties(&g.now(), band()), vec![]);
}

/// A body is no thing to follow, nor is the sign itself.
#[test]
fn i9211_a_sign_follows_neither_a_body_nor_itself() {
    let mut g = Game::with_one(SIGN, at_the_table());
    for of in [member(0), member(1)] {
        for verb in ["test:follow", "test:follow_any"] {
            let body = act(&mut g, 0, verb, Some(of));
            refused(body, "bad_input", "next: ask again with a thing");
        }
    }
    for verb in ["test:follow", "test:follow_any"] {
        let own = act(&mut g, 0, verb, Some(band()));
        refused(own, "tied_to_itself", "next: ask again with another thing");
    }
    assert_eq!(ties(&g.now(), band()), vec![]);
}

/// A gate tied to the table reads the table's pile through its tie: shut while no card is down, open once one is.
#[test]
fn i9211_a_gate_opens_by_the_state_of_the_thing_it_is_tied_to() {
    let mut g = Game::with_one(GATE, at_the_table());
    let none = act(&mut g, 0, "test:open", None);
    refused(none, "not_linked", "it has no listens in sight");
    act(&mut g, 0, "test:listen_to", Some(wheel())).expect("tied");
    assert_eq!(
        ties(&g.now(), band()),
        vec![(wheel(), "test:listens".to_owned())]
    );
    refused(act(&mut g, 1, "test:open", None), "field_differs", "pile");
    let tidied = g.sent(2, "test:tidy_up", 330);
    assert_eq!(tidied(), vec![Ok(())], "one card is down");
    act(&mut g, 1, "test:open", None).expect("it opens");
    assert_eq!(own(&g.now()), Some(Value::Uint(1)));
}

/// Another gate listens to this one first, and only then does this one listen to the table: it reads the table through the
/// tie it made itself, never the gate that is tied to it. With no tie of its own it listens to nothing.
#[test]
fn i9211_a_gate_another_listens_to_reads_only_the_thing_it_listens_to_itself() {
    let mut g = Game::with_two(GATE, at_the_table(), &[]);
    act_at(&mut g, 0, second_band(), "test:listen_to", Some(band())).expect("tied to this one");
    let none = act(&mut g, 0, "test:open", None);
    refused(none, "not_linked", "it has no listens in sight");
    act(&mut g, 0, "test:listen_to", Some(wheel())).expect("tied");
    refused(act(&mut g, 1, "test:open", None), "field_differs", "pile");
    let tidied = g.sent(2, "test:tidy_up", 330);
    assert_eq!(tidied(), vec![Ok(())], "one card is down");
    act(&mut g, 1, "test:open", None).expect("it opens");
    assert_eq!(own(&g.now()), Some(Value::Uint(1)));
}

/// How far the thing is asks nothing: it must be one the asking Soul has in its own copy of the world, and one not kept
/// from it. A thing in a closed container is refused in the words of an id that never was in the world, which give
/// nothing away about it. One who sees into the container ties the sign to it, and then the others are told the sign
/// is tied, and never to what.
#[test]
fn i9211_a_thing_in_a_closed_box_is_refused_in_words_that_give_nothing_away_about_it() {
    let mut g = Game::with_one_shut(SIGN, at_the_table(), &[0]);
    let hidden = question_stand();
    let never = id(9_999);
    let words = |why: String, of: Id| why.replace(&replica::world_model::show(of), "it");
    let there = act(&mut g, 1, "test:follow", Some(hidden));
    let there = refused(there, "thing-missing", "");
    let nowhere = act(&mut g, 1, "test:follow", Some(never));
    let nowhere = refused(nowhere, "thing-missing", "");
    assert_eq!(words(there, hidden), words(nowhere, never));
    assert_eq!(ties(&g.now(), band()), vec![]);
    // The loose hand of cards lies metres off: far, in sight, and taken.
    act(&mut g, 1, "test:follow", Some(loose_hand())).expect("in sight");
    act(&mut g, 1, "test:unfollow", None).expect("free");
    act(&mut g, 0, "test:follow", Some(hidden)).expect("its owner sees it");
    assert_eq!(
        ties(&g.now(), band()),
        vec![(hidden, "test:follows".to_owned())]
    );
    let why = refused(act(&mut g, 1, "test:raise", None), "already_linked", "tied");
    let shown = replica::world_model::show(hidden);
    assert!(
        !why.contains(&shown),
        "it names nothing kept from them: {why}"
    );
}
