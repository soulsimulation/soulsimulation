//! #8854: a played card is in one place. On the card table's served world (`table_leave.rs`: content's table and hand,
//! read as written) the pack, the pile and every hand add up to 52 cards after every part of the world's log, so no
//! step writes one end of a move without the other: over a round, a player who leaves in the middle by the table's own
//! leave or by rising, one who comes in late, a deal after the round, a hand played empty and drawn again, and a
//! restart. `cargo test -p worldd --test acts played_card -- --nocapture`.
use super::table_leave::{Game, held_by, holders, member, seated, start_of, table_at};
use super::*;

/// How many cards `node` holds (the count's number, 28, is the same on the table and on a hand), `or` with none said.
fn count(r: &Replica, node: Id, field: u64, or: i64) -> i64 {
    let t = r.tree();
    match t
        .handle(node)
        .and_then(|h| t.node(h))
        .expect("the thing")
        .fields()
        .get(&field)
    {
        Some(Value::Uint(n)) => i64::try_from(*n).unwrap(),
        None => or,
        other => panic!("a count: {other:?}"),
    }
}

/// The cards in the pack, on the pile, and in each player's hand (none held: none).
fn cards(r: &Replica) -> (i64, i64, [i64; 3]) {
    let hand = |k| {
        held_by(r, member(k))
            .into_iter()
            .map(|h| count(r, h, 28, 0))
            .sum()
    };
    (
        count(r, wheel(), 28, 52),
        count(r, wheel(), 30, 0),
        [hand(0), hand(1), hand(2)],
    )
}

/// Every card is somewhere, once, after every part of the log read again from the start.
fn all_there(g: &Game, what: &str) {
    for (n, (pack, pile, hands)) in g.after_each_part(cards).into_iter().enumerate() {
        assert_eq!(
            pack + pile + hands.iter().sum::<i64>(),
            52,
            "{what}: after part {n}: pack {pack}, pile {pile}, hands {hands:?}"
        );
    }
}

/// A round with a player who leaves in the middle (by the table's own `leave`, then by rising), one who comes in late, the
/// pile taken and a new deal.
#[test]
fn i8854_pack_pile_and_hands_add_up_after_every_step_also_when_a_player_leaves_or_comes_late() {
    for how in ["leave", "rise"] {
        let mut g = Game::empty(false);
        g.ok(0, "test:sit_in", 200);
        g.ok(1, "test:sit_in", 200);
        assert_eq!(cards(&g.now()), (42, 0, [5, 5, 0]), "{how}: two dealt in");
        g.ok(0, "test:deal", 20);
        g.ok(0, "test:play_card", 60);
        assert_eq!(cards(&g.now()), (42, 1, [4, 5, 0]), "{how}: one played");
        // The third comes in late, after the first card.
        g.ok(2, "test:sit_in", 200);
        g.ok(1, "test:play_card", 60);
        assert_eq!(cards(&g.now()), (37, 2, [4, 4, 5]), "{how}: one late");
        // The second leaves in the middle: its four go back to the pack, its card stays on the pile.
        if how == "leave" {
            g.ok(1, "test:leave", 200);
        } else {
            g.rise(&[1]);
        }
        assert!(held_by(&g.now(), member(1)).is_empty(), "{how}: no hand");
        assert_eq!(cards(&g.now()), (41, 2, [4, 0, 5]), "{how}: one left");
        let turn = holders(&g.now(), ":turn")[0];
        g.ok(turn, "test:play_card", 60);
        g.ok(2 - turn, "test:play_card", 60);
        assert_eq!(cards(&g.now()), (41, 4, [3, 0, 4]), "{how}: the trick");
        g.ok(2 - turn, "test:take_the_pile", 20);
        g.ok(2, "test:deal", 20);
        assert_eq!(cards(&g.now()), (45, 0, [3, 0, 4]), "{how}: a new round");
        all_there(&g, how);
        g.world.stop();
    }
}

/// The world stops in the middle of a round and starts on its own log: every card is where it was, and the round goes on.
#[test]
fn i8854_a_restart_in_the_middle_of_a_round_loses_and_doubles_no_card() {
    let mut g = Game::new(false);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (37, 1, [4, 5, 5]));
    g = g.reopen();
    g.ok(1, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (37, 2, [4, 4, 5]));
    g.rise(&[1]);
    assert_eq!(cards(&g.now()), (41, 2, [4, 0, 5]));
    g = g.reopen();
    assert_eq!(cards(&g.now()), (41, 2, [4, 0, 5]), "the leave, replayed");
    all_there(&g, "restart");
    g.world.stop();
}

/// A player alone plays its five cards (a round is four): its hand is empty, so a sixth is refused and nothing is
/// written; it draws a new hand of five, never while it still holds a card.
#[test]
fn i8854_an_empty_hand_plays_nothing_and_draws_five() {
    let mut g = Game::empty(false);
    g.ok(0, "test:sit_in", 200);
    g.ok(0, "test:deal", 20);
    let refused = |g: &mut Game, verb: &str| {
        let was = cards(&g.now());
        let a = g.all(vec![(0, verb, Some(wheel()), BTreeMap::new())], 60);
        assert!(a[0].is_err(), "{verb}: {a:?}");
        assert_eq!(cards(&g.now()), was, "{verb}: nothing moved");
    };
    for _ in 0..4 {
        g.ok(0, "test:play_card", 60);
    }
    refused(&mut g, "test:draw_a_hand");
    g.ok(0, "test:take_the_pile", 20);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (51, 1, [0, 0, 0]));
    refused(&mut g, "test:play_card");
    g.ok(0, "test:draw_a_hand", 20);
    assert_eq!(cards(&g.now()), (46, 1, [5, 0, 0]));
    g.ok(0, "test:play_card", 60);
    all_there(&g, "one player");
    g.world.stop();
}

/// The table as built with `pack` cards in its pack and `pile` on its pile.
fn table_with(pack: u64, pile: u64) -> Game {
    Game::holding(
        false,
        BTreeMap::from([(28, Value::Uint(pack)), (30, Value::Uint(pile))]),
    )
}

/// `k`'s act `verb` at the table is refused and moves no card; the words it is refused with.
fn refused(g: &mut Game, k: usize, verb: &str) -> String {
    let was = cards(&g.now());
    let mut a = g.all_said(vec![(k, verb, Some(wheel()), BTreeMap::new())], 200);
    let why = a.remove(0).expect_err("refused");
    println!("#8880 {verb}: {why}");
    assert_eq!(cards(&g.now()), was, "{verb}: nothing moved");
    why
}

/// #8880: a player who sits in again is refused, with cards in hand and with none, and the way on it is told works: it
/// leaves, its cards go back, and it is dealt in afresh. Two sit-ins asked in one tick give one hand.
#[test]
fn i8880_a_player_has_one_hand_and_is_told_how_to_be_dealt_in_again() {
    let mut g = Game::empty(false);
    let both = g.all(
        vec![
            (0, "test:sit_in", Some(wheel()), BTreeMap::new()),
            (0, "test:sit_in", Some(wheel()), BTreeMap::new()),
        ],
        300,
    );
    assert!(both.iter().any(Result::is_ok), "sat in: {both:?}");
    assert_eq!(cards(&g.now()), (47, 0, [5, 0, 0]), "one hand: {both:?}");
    let why = refused(&mut g, 0, "test:sit_in");
    assert!(why.contains("already_linked"), "{why}");
    assert!(why.contains("play the cards you hold"), "{why}");
    assert!(why.ends_with("next: leave"), "{why}");
    g.ok(0, "test:deal", 20);
    for _ in 0..4 {
        g.ok(0, "test:play_card", 60);
    }
    g.ok(0, "test:take_the_pile", 20);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (51, 1, [0, 0, 0]), "its hand is empty");
    refused(&mut g, 0, "test:sit_in");
    assert_eq!(held_by(&g.now(), member(0)).len(), 1, "still one hand");
    g.ok(0, "test:leave", 200);
    g.ok(0, "test:sit_in", 400);
    assert_eq!(cards(&g.now()), (46, 1, [5, 0, 0]), "dealt in afresh");
    assert_eq!(held_by(&g.now(), member(0)).len(), 1, "one hand");
    all_there(&g, "sat in again");
    g.world.stop();
}

/// #8880: a deal whose pile does not fit (56 cards about, as in a world whose hands were dealt before #8854) is refused
/// with words that name steps that work (leave, sit in, deal), and those steps are then done. The `next` the world adds
/// to the refusal is not checked here.
#[test]
fn i8880_the_refused_deal_names_steps_that_work() {
    let mut g = table_with(52, 4);
    g.ok(0, "test:sit_in", 200);
    g.ok(0, "test:deal", 20);
    for _ in 0..4 {
        g.ok(0, "test:play_card", 60);
    }
    g.ok(0, "test:take_the_pile", 20);
    assert_eq!(cards(&g.now()), (51, 4, [1, 0, 0]));
    let why = refused(&mut g, 0, "test:deal");
    assert!(why.contains("else leave, then sit in; then deal"), "{why}");
    g.ok(0, "test:leave", 200);
    g.ok(0, "test:sit_in", 400);
    g.ok(0, "test:deal", 20);
    assert_eq!(cards(&g.now()), (51, 0, [5, 0, 0]));
    g.world.stop();
}

/// #8880: 54 cards about: the pack has no room for the last two of a leaver's hand, so they stay in it. They are there
/// after a restart. Sitting in is refused while it holds them, before and after a restart, with `sit_back_in` as the
/// way, at a table nobody else is at, and giving the hand back is refused, as the pack has no room for it whole.
/// `sit_back_in` seats it with the one hand and deals none; once another is dealt in, the pack has room and it plays
/// them.
#[test]
fn i8880_a_kept_hand_survives_a_restart_and_is_played() {
    let sum = |g: &Game| {
        let (pack, pile, hands) = cards(&g.now());
        pack + pile + hands.iter().sum::<i64>()
    };
    let mut g = table_with(50, 4);
    g.ok(0, "test:sit_in", 200);
    g.ok(0, "test:deal", 20);
    assert_eq!(cards(&g.now()), (49, 0, [5, 0, 0]));
    g.ok(0, "test:leave", 200);
    assert_eq!(cards(&g.now()), (52, 0, [2, 0, 0]), "two did not fit");
    assert!(holders(&g.now(), ":player").is_empty(), "it is out");
    let kept = held_by(&g.now(), member(0))[0];
    g = g.reopen();
    assert_eq!(held_by(&g.now(), member(0)), vec![kept], "the same hand");
    assert_eq!(cards(&g.now()), (52, 0, [2, 0, 0]), "after the restart");
    // One hand for one player: sitting in with a table hand held is refused, by name, and the way it names works. Nobody
    // else is at the table, and the pack has no room for the kept cards, so giving them back is no way in.
    let why = refused(&mut g, 0, "test:sit_in");
    assert!(why.starts_with("holding_kind: "), "{why}");
    assert!(why.contains("sit_back_in sits you in with it"), "{why}");
    assert!(why.ends_with("next: sit_back_in"), "{why}");
    assert_eq!(held_by(&g.now(), member(0)), vec![kept], "no second hand");
    g = g.reopen();
    let again = refused(&mut g, 0, "test:sit_in");
    assert_eq!(again, why, "the same after a restart");
    // Giving the hand back is refused by name: the pack has no room for it whole.
    let back = refused(&mut g, 0, "test:give_back");
    assert!(back.starts_with("no_room: "), "{back}");
    g.ok(0, "test:sit_back_in", 400);
    assert!(seated(&g.now(), member(0)), "seated");
    assert_eq!(
        held_by(&g.now(), member(0)),
        vec![kept],
        "with the one hand it holds"
    );
    assert_eq!(cards(&g.now()), (52, 0, [2, 0, 0]), "and nothing dealt");
    // A card goes through the pack to the pile, so a full pack takes none; a second player dealt in makes room.
    g.ok(1, "test:sit_in", 400);
    g.ok(0, "test:deal", 20);
    for (k, left) in [(0, 1), (1, 1), (0, 0)] {
        g.ok(k, "test:play_card", 60);
        assert_eq!(
            count(&g.now(), kept, 28, 0),
            left,
            "the kept hand is played"
        );
        assert_eq!(sum(&g), 54);
    }
    g = g.reopen();
    assert_eq!((cards(&g.now()).1, sum(&g)), (3, 54), "replayed");
    g.world.stop();
}

/// #8880: a seat whose player has just left and still stands by it is refused to the next one with who stands there and
/// what to do; once that one has walked off, the same act is done.
#[test]
fn i8880_a_seat_its_last_player_still_stands_by_is_refused_with_a_step_that_works() {
    let mut g = Game::new(false);
    g.ok(1, "test:leave", 200);
    // #8853: one who rises lands clear of its seat now, so "still stands by it" is its own doing: it walks back onto
    // the east seat's stand point (the table's `east_stand`) and stays there.
    let by = Vec3::new(table_at().x + 620_000, 0, table_at().z + 520_000);
    let stood = at(&g.now(), member(1));
    println!("#8880 the leaver stands at {stood:?} off its seat; walks to the stand point {by:?}");
    let onto = g.all(vec![(1, "eden:walk", Some(ground()), point(by))], 400);
    println!(
        "#8880 onto the stand point: {onto:?}, at {:?}",
        at(&g.now(), member(1))
    );
    // The east seat, by its number, for the second who sits in from the same side.
    let back = g.all(vec![(0, "test:leave", Some(wheel()), BTreeMap::new())], 200);
    assert!(back[0].is_ok(), "{back:?}");
    let off = (0, "eden:walk", Some(ground()), point(start_of(1)));
    let walked = g.all(vec![off], 600);
    println!("#8880 walk: {walked:?}");
    let a = g.all(
        vec![(0, "test:sit_in", Some(wheel()), BTreeMap::new())],
        400,
    );
    println!("#8880 the freed seat: {a:?}");
    assert_eq!(
        a,
        vec![Err("place-way-taken".to_owned())],
        "refused while it stands there"
    );
    let off = (1, "eden:walk", Some(ground()), point(start_of(0)));
    let walked = g.all(vec![off], 600);
    println!("#8880 the leaver walks off: {walked:?}");
    // The step it names, the way taken, works: once that one has walked off, the same act is done.
    g.ok(0, "test:sit_in", 400);
    assert!(seated(&g.now(), member(0)));
    g.world.stop();
}
