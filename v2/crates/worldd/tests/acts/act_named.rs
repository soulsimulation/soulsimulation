//! #8122: the entry that ends an act (`souls:act-ended`) says which act it was (field 12, `namespace:form`) and at what
//! thing (13), only when all of it is everyone's: every reader near the actor gets that entry. On the card table's served
//! world (`table_leave.rs`). `cargo test -p worldd --test acts act_named -- --nocapture`.
use super::table_leave::{Game, member, question_stand, stand_at, start_of, table_at};
use super::*;
use replica::views::Level;
use replica::who_may::{F_ACCESS, F_OWNER};

/// What an act's end says: how it ended, and the act and the thing where it names them.
type End = (String, Option<String>, Option<Id>);

fn words(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Bytes(b) => Some(String::from_utf8(b.clone()).expect("words")),
        other => panic!("words: {other:?}"),
    }
}

fn end(f: &BTreeMap<u64, Value>) -> End {
    (
        words(f.get(&2)).expect("how it ended"),
        words(f.get(&12)),
        f.get(&13)
            .map(|v| replica::effects::read_id(v).expect("an id")),
    )
}

/// The ends of member `k`'s acts in the world's log, oldest first.
fn ends(g: &Game, k: usize) -> Vec<End> {
    g.events(answers::FORM_ENDED)
        .iter()
        .filter(|(_, f, _)| f.get(&1) == Some(&member(k).to_value()))
        .map(|(_, f, _)| end(f))
        .collect()
}

fn done(act: &str, thing: Id) -> End {
    ("done".to_owned(), Some(act.to_owned()), Some(thing))
}

fn unnamed(how: &str) -> End {
    (how.to_owned(), None, None)
}

/// A card played is told to a player at the table by its name and its table, and to nobody 15 m off; an act given up is
/// not named. (One that takes its own thing out of the world is: `a1_a6_halve_...` in `setdown.rs`.)
#[test]
fn i8122_an_acts_end_names_it_only_where_all_of_it_is_everyones() {
    let far = Vec3::new(table_at().x - 15_000_000, 0, table_at().z);
    let mut g = Game::from(vec![start_of(0), start_of(1), start_of(2), far]);
    g.sit(0, 200);
    g.sit(1, 200);
    let sat = ends(&g, 0);
    println!("#8122 sat in: {sat:?}");
    assert_eq!(sat[0], done("test:sit_in", wheel()));

    // Begun and given up for the next act: it changed nothing, and it is not said what it was.
    let given_up = g.sent(0, "test:tidy_up", 20);
    g.ok(0, "test:deal", 20);
    println!("#8122 given up: {:?}", given_up());
    let now = ends(&g, 0);
    let [.., tidied, dealt] = now.as_slice() else {
        panic!("two ends: {now:?}")
    };
    assert_ne!(tidied.0, "done");
    assert_eq!((&tidied.1, &tidied.2), (&None, &None), "{now:?}");
    assert_eq!(*dealt, done("test:deal", wheel()));

    g.ok(0, "test:play_card", 60);
    assert_eq!(ends(&g, 0).last(), Some(&done("test:play_card", wheel())));

    // What each is sent, read from the view tier: the one beside it is told the act, the one far off is told nothing.
    let views = g.views(&[member(1), member(0), member(3)], Level::Full);
    let told = |at: usize| -> Vec<End> {
        views[at]
            .0
            .iter()
            .filter(|(_, n, f)| {
                n == answers::FORM_ENDED && f.get(&1) == Some(&member(0).to_value())
            })
            .map(|(_, _, f)| end(f))
            .collect()
    };
    println!("#8122 beside: {:?}; far off: {:?}", told(0), told(2));
    assert!(told(0).contains(&done("test:play_card", wheel())));
    assert!(told(2).is_empty(), "nothing reaches the one far off");
    g.world.stop();
}

/// At a table with one act that touches what only its owner may read, a vote, no act is named: to one beside them the
/// end of a vote and the end of a deal by the same player are the same, so a missing name does not tell who voted.
#[test]
fn i8122_a_kept_act_silences_its_kind_so_a_missing_name_tells_nothing() {
    let mut g = Game::ballot();
    g.sit(0, 200);
    g.sit(1, 200);
    for act in ["test:vote", "test:deal"] {
        g.ok(0, act, 20);
        assert_eq!(ends(&g, 0).last(), Some(&unnamed("done")), "{act}");
    }
    let views = g.views(&[member(1), member(0)], Level::Full);
    let told: Vec<_> = views[0]
        .0
        .iter()
        .filter(|(_, n, f)| n == answers::FORM_ENDED && f.get(&1) == Some(&member(0).to_value()))
        .map(|(_, _, f)| f)
        .collect();
    println!("#8122 vote and deal, as one beside is told: {told:?}");
    let [.., vote, deal] = told.as_slice() else {
        panic!("two ends: {told:?}")
    };
    assert_eq!(vote, deal);
    g.world.stop();
}

/// The same act on the same stand: named with the stand in the open, not with it in a closed container.
#[test]
fn i8122_an_act_on_a_thing_in_a_closed_container_is_not_named() {
    let s = stand_at();
    let starts = || {
        [
            (-1_500_000, 2_500_000),
            (0, 3_500_000),
            (1_500_000, 2_500_000),
            (2_500_000, 500_000),
        ]
        .map(|(dx, dz)| Vec3::new(s.x + dx, 0, s.z + dz))
        .to_vec()
    };
    for (what, mut g, want) in [
        (
            "open",
            Game::with_stand(starts()),
            done("test:post_question", question_stand()),
        ),
        ("shut", Game::with_stand_shut(starts()), unnamed("done")),
    ] {
        g.all(Vec::new(), 20);
        let words = super::line_role::words(1);
        let pair = Value::Array(vec![Value::Bytes(b"words".to_vec()), words]);
        let args = BTreeMap::from([(1, Value::Array(vec![pair]))]);
        let r = g.all_said(
            vec![(0, "test:post_question", Some(question_stand()), args)],
            60,
        );
        assert!(r[0].is_ok(), "{what}: {r:?}");
        println!("#8122 {what}: {:?}", ends(&g, 0));
        assert_eq!(ends(&g, 0), [want], "{what}");
        g.world.stop();
    }
}

/// An act on a thing marked private is its owner's business: done, and not named.
#[test]
fn i8122_an_act_on_a_private_thing_is_not_named() {
    let marks = BTreeMap::from([(F_OWNER, member(0).to_value()), (F_ACCESS, Value::Uint(2))]);
    let mut g = Game::holding(false, marks);
    g.ok(0, "test:sit_in", 200);
    assert_eq!(ends(&g, 0), [unnamed("done")]);
    g.world.stop();
}

/// #9680: `clear_away`, whose one effect takes the table itself out of the world, is done. The table has walk boxes, so
/// its removal is written in a part of its own (#7820): before, the table was gone and the act refused `node-missing`.
#[test]
fn i9680_a_table_cleared_away_by_its_own_act_is_done() {
    let mut g = Game::from(vec![start_of(0)]);
    let clear = (0, "test:clear_away", Some(wheel()), BTreeMap::new());
    let answers = g.all_said(vec![clear], 60);
    let there = g.now().tree().handle(wheel()).is_some();
    println!(
        "#9680 clear_away: {answers:?}; there {there}; {:?}",
        ends(&g, 0)
    );
    g.world.stop();
    assert!(!there, "the table is gone");
    assert!(answers[0].is_ok(), "done: {answers:?}");
}
