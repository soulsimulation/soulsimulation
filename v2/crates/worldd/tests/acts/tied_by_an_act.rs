//! #9211: a thing tied to another by an act, on a served world (lockstep, 50 ms a tick). Two kinds of these tests' own, so
//! nothing here is one family's: a sign that has a level of its own or follows another thing, never both, and a gate that
//! opens only while the thing it listens to is over (the card table's phase). What they follow is the card table, a
//! loose hand of its cards, a cup in another's hand, or a thing in a closed container. The tie is the thing's own, made and taken down by its forms; it clears what the kind
//! says in the same entry, holds over a restart, and never leads to a body, to the thing itself, to one that is gone or
//! to one the asker may not see.
//! `cargo test -p worldd --test acts tied_by_an_act -- --nocapture`.
use super::table_leave::{Game, One, band, loose_hand, member, question_stand, start_of, table_at};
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
          "needs": [{ "need": "state", "link": "listens", "field": "phase", "is": "over" }],
          "effects": [{ "change": "set", "field": "open", "to": true, "event": "opened" }] },
        "listen_to": { "who": "anyone", "starts": "act", "steps": [], "takes": { "source": { "type": "thing" } },
          "needs": [{ "need": "unlinked", "link": "listens", "side": "own" }],
          "effects": [{ "change": "link", "link": "listens", "from": { "arg": "source" }, "event": "listened" }] } },
      "text": { "card": "A gate that opens when what it listens to is over." }, "card": { "text": "card" } }"#,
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
        .filter(|(_, ty)| ty == "test:follows" || ty == "test:listens")
        .collect()
}

fn own(r: &Replica) -> Option<Value> {
    let t = r.tree();
    let node = t.handle(band()).and_then(|h| t.node(h))?;
    node.fields().get(&OWN).cloned()
}

/// `k`'s act `verb` at the sign or the gate, with what it names: its one answer, a refusal with its words.
fn act(g: &mut Game, k: usize, verb: &str, of: Option<Id>) -> Result<(), String> {
    let args = of.map(source).unwrap_or_default();
    let said = g.all_said(vec![(k, verb, Some(band()), args)], 5);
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

/// What it is told to follow, a cup in another's hand, is gone within a few ticks of the act, before it, after it and in the
/// same one: the sign is never left tied to a thing that is gone, and it is free after.
#[test]
fn i9211_a_sign_is_never_left_tied_to_a_thing_that_is_gone() {
    let by_the_cup = Vec3::new(table_at().x - 1_000_000, 0, table_at().z - 3_000_000);
    let there = |r: &Replica| r.tree().handle(vessel()).is_some();
    // The second Soul has the cup in hand; the world has run 20 ticks.
    let holding = || {
        let mut g = Game::with_one(SIGN, vec![start_of(0), by_the_cup, start_of(2)]);
        let up = g.sent_to(1, "test:pick_it_up", Some(vessel()), BTreeMap::new(), 20);
        assert_eq!(up(), vec![Ok(())], "it has the cup");
        g
    };
    let discards = |g: &mut Game, ticks: i64| {
        g.sent_to(1, "test:discard", Some(vessel()), BTreeMap::new(), ticks)
    };
    let mut g = holding();
    let alone = discards(&mut g, 400);
    assert_eq!(alone(), vec![Ok(())], "the cup is gone");
    let takes = g.when(|r| !there(r)) / 50_000 - 20;
    let mut tied = Vec::new();
    for late in -4..=4 {
        let mut g = holding();
        let gone = discards(&mut g, takes + late - 1);
        let follow = g.sent_to(0, "test:follow", Some(band()), source(vessel()), 60);
        let (gone, follow) = (gone(), follow());
        println!("#9211 its source gone, {late} ticks apart: {gone:?}, {follow:?}");
        assert_eq!(gone, vec![Ok(())], "a tie holds nobody back: {late}");
        assert_eq!(follow.len(), 1, "answered once: {late}");
        if let Err(why) = &follow[0] {
            assert!(why.starts_with("thing-missing: "), "{late}: {why}");
        }
        let stray = |r: &Replica| !there(r) && !ties(r, band()).is_empty();
        assert!(!g.after_each_part(stray).contains(&true), "{late}");
        act(&mut g, 0, "test:raise", None).expect("free");
        act(&mut g, 0, "test:follow", Some(loose_hand())).expect("another thing");
        tied.push((late, follow[0].is_ok()));
    }
    // Asked a tick later, it lands a tick later: where the answer changes between two runs a tick apart, the cup went in the
    // tick of the act in one of them.
    let turns: Vec<_> = tied.windows(2).filter(|w| w[0].1 != w[1].1).collect();
    assert_eq!(turns.len(), 1, "tied before it went, refused after: {tied:?}");
    assert!(tied[0].1, "{tied:?}");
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

/// A gate tied to the table reads the table's phase through its tie: shut while the table is not over, open once it is.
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
    refused(act(&mut g, 1, "test:open", None), "field_differs", "phase");
    let over = g.sent(2, "test:tidy_up", 330);
    assert_eq!(over(), vec![Ok(())], "the table is over");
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
