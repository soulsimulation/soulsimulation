//! #8854: a played card is in one place. On the card table's served world (`table_leave.rs`: content's table and hand,
//! read as written) the pack, the pile and every hand add up to 52 cards after every part of the world's log, so no
//! step writes one end of a move without the other: over a round, a player who leaves in the middle by the table's own
//! leave or by rising, one who comes in late, a deal after the round, a hand played empty and drawn again, and a
//! restart. #9210: four who set off for the table together all get their seats, and one who sits in during a round draws its
//! hand and plays. `cargo test -p worldd --test acts played_card -- --nocapture`.
use super::table_leave::{
    Game, Shut, held_by, holders, loose_hand, member, seated, second_table, start_of, table_at,
};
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

/// `k` plays its card: the fourth of a round by the act that is for it (#9298), any other by `play_card`.
fn play(g: &mut Game, k: usize) {
    let three = count(&g.now(), wheel(), 30, 0) == 3;
    let verb = if three {
        "test:play_fourth_card"
    } else {
        "test:play_card"
    };
    g.ok(k, verb, 60);
}

/// A round with a player who leaves in the middle (by the table's own `leave`, then by rising), one who comes in late, the
/// pile taken and a new deal.
#[test]
fn i8854_pack_pile_and_hands_add_up_after_every_step_also_when_a_player_leaves_or_comes_late() {
    for how in ["leave", "rise"] {
        let mut g = Game::empty(false);
        g.sit(0, 200);
        g.sit(1, 200);
        assert_eq!(
            cards(&g.now()),
            (42, 0, [5, 5, 0]),
            "{how}: two hands drawn"
        );
        g.ok(0, "test:deal", 20);
        g.ok(0, "test:play_card", 60);
        assert_eq!(cards(&g.now()), (42, 1, [4, 5, 0]), "{how}: one played");
        // The third comes in late, after the first card.
        g.sit(2, 200);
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
        g.ok(2 - turn, "test:play_fourth_card", 60);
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

/// A player alone plays its five cards (a round is four): with the last the emptied hand is gone (#9210), so a sixth is
/// refused, naming the draw, and nothing is written; it draws a new hand of five, never while it still holds a card.
#[test]
fn i8854_an_empty_hand_plays_nothing_and_draws_five() {
    let mut g = Game::empty(false);
    g.sit(0, 200);
    g.ok(0, "test:deal", 20);
    let refused = |g: &mut Game, verb: &str| {
        let was = cards(&g.now());
        let a = g.all(vec![(0, verb, Some(wheel()), BTreeMap::new())], 60);
        assert!(a[0].is_err(), "{verb}: {a:?}");
        assert_eq!(cards(&g.now()), was, "{verb}: nothing moved");
    };
    for _ in 0..4 {
        play(&mut g, 0);
    }
    refused(&mut g, "test:draw_a_hand");
    g.ok(0, "test:take_the_pile", 20);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (51, 1, [0, 0, 0]));
    assert!(held_by(&g.now(), member(0)).is_empty(), "no empty hand");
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

/// #10005: with no round on, before the first deal and again after a win, a play, a fourth play and a take of the pile
/// each name the deal as the next step, and the deal is done. The pile is taken by who played the card on top, so its
/// words say that first. One who sits at no table is told to sit in, which is what the deal needs.
#[test]
fn i10005_with_no_round_on_every_act_of_a_round_names_the_deal() {
    let mut g = Game::shipped();
    g.ok(2, "test:leave", 200);
    let mut wrong = Vec::new();
    for when in ["before a deal", "after a win"] {
        for (verb, part) in [
            ("play_card", "its turn, "),
            ("play_fourth_card", "its turn, "),
            ("take_the_pile", "its top, "),
        ] {
            let why = refused(&mut g, 1, &format!("test:{verb}"));
            println!("#9990 {when}, {verb}: {why}");
            if !why.contains(part) || !why.ends_with("; next: deal") {
                wrong.push(format!("{when}, {verb}: {why}"));
            }
        }
        let why = refused(&mut g, 2, "test:play_card");
        println!("#9990 {when}, not at the table: {why}");
        if !why.ends_with("; next: sit_in") {
            wrong.push(format!("{when}, not at the table: {why}"));
        }
        g.ok(1, "test:deal", 20);
        // While the round is on, the turn is another's: the deal is no way to it.
        let why = refused(&mut g, 0, "test:play_card");
        println!("#9990 a round is on, off its turn: {why}");
        if why.ends_with("; next: deal") {
            wrong.push(format!("off its turn: {why}"));
        }
        for _ in 0..4 {
            let turn = holders(&g.now(), ":turn")[0];
            play(&mut g, turn);
        }
        let top = holders(&g.now(), ":top")[0];
        g.ok(top, "test:take_the_pile", 20);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    g.world.stop();
}

/// #8880: a player who sits in again is refused, with cards in hand and with none, and the way on it is told works: it
/// leaves, its cards go back, and it sits in and draws afresh. A second draw is refused: one hand for one player, also
/// when two are asked in one tick.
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
    assert_eq!(cards(&g.now()), (52, 0, [0, 0, 0]), "a seat, no cards yet");
    let drawn = g.all(
        vec![
            (0, "test:draw_a_hand", Some(wheel()), BTreeMap::new()),
            (0, "test:draw_a_hand", Some(wheel()), BTreeMap::new()),
        ],
        40,
    );
    assert!(drawn.iter().any(Result::is_ok), "drew: {drawn:?}");
    assert_eq!(cards(&g.now()), (47, 0, [5, 0, 0]), "one hand: {drawn:?}");
    let why = refused(&mut g, 0, "test:draw_a_hand");
    assert!(why.starts_with("holding_kind: "), "{why}");
    let why = refused(&mut g, 0, "test:sit_in");
    assert!(why.contains("already_linked"), "{why}");
    assert!(why.contains("play the cards you hold"), "{why}");
    assert!(why.ends_with("next: leave"), "{why}");
    g.ok(0, "test:deal", 20);
    for _ in 0..4 {
        play(&mut g, 0);
    }
    g.ok(0, "test:take_the_pile", 20);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (51, 1, [0, 0, 0]), "its last card played");
    refused(&mut g, 0, "test:sit_in");
    assert!(held_by(&g.now(), member(0)).is_empty(), "no hand");
    g.ok(0, "test:leave", 200);
    g.sit(0, 400);
    assert_eq!(cards(&g.now()), (46, 1, [5, 0, 0]), "drawn afresh");
    assert_eq!(held_by(&g.now(), member(0)).len(), 1, "one hand");
    all_there(&g, "sat in again");
    g.world.stop();
}

/// #9210: what a Soul took earlier in one tick is in its hands for the needs of its next act in that tick: one that picks up
/// a table hand and draws holds one, and an act at a thing of no game that needs empty hands is refused after a take. Asked
/// the other way round both are done: nothing was in hand yet.
#[test]
fn i9210_what_was_taken_in_a_tick_is_in_hand_for_the_next_act_of_that_tick() {
    let mut g = Game::empty(false);
    g.ok(0, "test:sit_in", 300);
    let sent = |verb, thing| (0, verb, Some(thing), BTreeMap::new());
    let a = g.all_said(
        vec![
            sent("test:pick_it_up", loose_hand()),
            sent("test:draw_a_hand", wheel()),
        ],
        40,
    );
    println!("#9210 a take, then a draw: {a:?}");
    assert!(a.iter().any(Result::is_ok), "taken: {a:?}");
    assert!(
        a.iter()
            .any(|x| x.as_ref().is_err_and(|e| e.starts_with("holding_kind"))),
        "the draw: {a:?}"
    );
    assert_eq!(held_by(&g.now(), member(0)), [loose_hand()], "one hand");
    let b = g.all_said(
        vec![
            (1, "test:rinse", Some(vessel()), BTreeMap::new()),
            (1, "test:pick_it_up", Some(vessel()), BTreeMap::new()),
        ],
        60,
    );
    println!("#9210 empty hands, then a take: {b:?}");
    assert!(b.iter().all(Result::is_ok), "both: {b:?}");
    let mut g = Game::empty(false);
    let c = g.all_said(
        vec![
            sent("test:pick_it_up", vessel()),
            sent("test:rinse", vessel()),
        ],
        60,
    );
    println!("#9210 a take, then empty hands: {c:?}");
    assert_eq!(c.iter().filter(|x| x.is_ok()).count(), 1, "{c:?}");
    assert!(
        c.iter()
            .any(|x| x.as_ref().is_err_and(|e| !e.starts_with("thing-reserved"))),
        "refused for its hands: {c:?}"
    );
    g.world.stop();
}

/// #8880: a deal whose pile does not fit (56 cards about, as in a world whose hands were dealt before #8854) is refused
/// with words that name steps that work (draw a hand when holding none, then deal), and those steps are then done. The
/// `next` the world adds to the refusal is not checked here.
#[test]
fn i8880_the_refused_deal_names_steps_that_work() {
    let mut g = table_with(52, 4);
    g.sit(0, 200);
    g.ok(0, "test:deal", 20);
    for _ in 0..4 {
        play(&mut g, 0);
    }
    g.ok(0, "test:take_the_pile", 20);
    assert_eq!(cards(&g.now()), (51, 4, [1, 0, 0]));
    let why = refused(&mut g, 0, "test:deal");
    assert!(
        why.contains("draw_a_hand if you hold no cards") && why.contains("then deal"),
        "{why}"
    );
    // Another who holds none sits in and draws: now the pile fits.
    g.sit(1, 400);
    g.ok(0, "test:deal", 20);
    assert_eq!(cards(&g.now()), (50, 0, [1, 5, 0]));
    g.world.stop();
}

/// #8880: 54 cards about: the pack has no room for the last two of a leaver's hand, so they stay in it. They are there
/// after a restart. Giving the hand back is refused, as the pack has no room for it whole, and the way that refusal
/// names works: it sits in with the one hand it holds, draws no second, and alone at the full pack it plays them.
#[test]
fn i8880_a_kept_hand_survives_a_restart_and_is_played() {
    let sum = |g: &Game| {
        let (pack, pile, hands) = cards(&g.now());
        pack + pile + hands.iter().sum::<i64>()
    };
    let mut g = table_with(50, 4);
    g.sit(0, 200);
    g.ok(0, "test:deal", 20);
    assert_eq!(cards(&g.now()), (49, 0, [5, 0, 0]));
    g.ok(0, "test:leave", 200);
    assert_eq!(cards(&g.now()), (52, 0, [2, 0, 0]), "two did not fit");
    assert!(holders(&g.now(), ":player").is_empty(), "it is out");
    let kept = held_by(&g.now(), member(0))[0];
    g = g.reopen();
    assert_eq!(held_by(&g.now(), member(0)), vec![kept], "the same hand");
    assert_eq!(cards(&g.now()), (52, 0, [2, 0, 0]), "after the restart");
    // Giving the hand back is refused by name: the pack has no room for it whole.
    let back = refused(&mut g, 0, "test:give_back");
    assert!(back.starts_with("no_room: "), "{back}");
    assert!(back.contains("sit in with it to play them"), "{back}");
    g.ok(0, "test:sit_in", 400);
    // One hand for one player: it draws no second.
    let why = refused(&mut g, 0, "test:draw_a_hand");
    assert!(why.starts_with("holding_kind: "), "{why}");
    assert!(seated(&g.now(), member(0)), "seated");
    assert_eq!(
        held_by(&g.now(), member(0)),
        vec![kept],
        "with the one hand it holds"
    );
    assert_eq!(cards(&g.now()), (52, 0, [2, 0, 0]), "and nothing drawn");
    // Alone at a full pack: a card goes from the pack to the pile and the pack is made up from the hand.
    g.ok(0, "test:deal", 20);
    for left in [1, 0] {
        g.ok(0, "test:play_card", 60);
        assert_eq!(cards(&g.now()).2[0], left, "the kept hand is played");
        assert_eq!(sum(&g), 54);
    }
    assert!(held_by(&g.now(), member(0)).is_empty(), "and gone");
    g = g.reopen();
    assert_eq!((cards(&g.now()).1, sum(&g)), (2, 54), "replayed");
    g.world.stop();
}

/// #8880, #8853 rule 2: a seat whose player has just left and still stands in its way. The next one's `sit_in` is no
/// longer refused: it waits, named once in its receipt with who stands there; that one's Soul is told once by the
/// world's `souls:make-way` (on the one who waits: 3 the still body, 4 the table, 5 until); it walks off; the same
/// intent then ends seated, with no second ask.
#[test]
fn i8880_a_seat_its_last_player_still_stands_by_waits_and_is_taken_once_it_walks_off() {
    let mut g = Game::new(false);
    g.ok(1, "test:leave", 200);
    // #8853: one who rises lands clear of its seat now, so "still stands by it" is its own doing: it walks back onto
    // the east seat's stand point (the table's `east_stand`) and stays there.
    let by = Vec3::new(table_at().x + 620_000, 0, table_at().z + 520_000);
    let onto = g.all(vec![(1, "eden:walk", Some(ground()), point(by))], 400);
    println!(
        "#8853 onto the stand point: {onto:?}, at {:?}",
        at(&g.now(), member(1))
    );
    // The east seat, by its number, for the second who sits in from the same side.
    let back = g.all(vec![(0, "test:leave", Some(wheel()), BTreeMap::new())], 200);
    assert!(back[0].is_ok(), "{back:?}");
    let off = (0, "eden:walk", Some(ground()), point(start_of(1)));
    let walked = g.all(vec![off], 600);
    println!("#8853 walk: {walked:?}");
    assert!(g.events("souls:make-way").is_empty(), "nobody told yet");
    // The sit is asked once; 10 s on (the leaver still there) the leaver walks off; the sit is answered done.
    let a = g.one_then(
        (0, "test:sit_in", Some(wheel()), BTreeMap::new()),
        200,
        (1, "eden:walk", Some(ground()), point(start_of(0))),
        800,
    );
    let told = g.events("souls:make-way");
    let waits = g.events("souls:place-way-waits");
    println!("#8853 answers {a:?}; told {told:?}; waits {waits:?}");
    assert_eq!(told.len(), 1, "the one in the way is told once: {told:?}");
    let (node, f, seq) = &told[0];
    assert_eq!(*node, member(0), "written on the one who waits");
    assert_eq!(f.get(&1), Some(&member(0).to_value()), "1: who waits");
    assert_eq!(
        f.get(&3),
        Some(&member(1).to_value()),
        "3: who stands still"
    );
    assert_eq!(f.get(&4), Some(&wheel().to_value()), "4: the thing");
    assert!(matches!(f.get(&5), Some(Value::Uint(_))), "5: until: {f:?}");
    // #8941: 6 the place the waiter's line runs to, on the ground both stand on: the east seat's point, 620 mm from the
    // table's middle (the line a step aside used to aim off), not the middle.
    let to = f
        .get(&6)
        .and_then(replica::intents::Stand::from_value)
        .expect("6: the place's point");
    let (dx, dz) = (to.at[0] - table_at().x, to.at[2] - table_at().z);
    println!("#8941 field 6 {to:?}: off the table's middle by ({dx}, {dz}) µm");
    assert_eq!(to.on, ground(), "6: on the ground");
    let off = (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt();
    assert!(
        (off - 620_000).abs() <= 1_000,
        "6: the east seat's place, 620 mm from the middle: ({dx}, {dz})"
    );
    assert_eq!(waits.len(), 1, "the one who waits is told once: {waits:?}");
    let words = match waits[0].1.get(&8) {
        Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
        other => panic!("the wait's words: {other:?}"),
    };
    assert!(
        words.contains("stands in the way and is told so") && words.contains("at most 60 s"),
        "{words}"
    );
    // Told while the leaver still stood there: before its walk off was answered.
    assert!(a.iter().all(|(_, r)| r.is_ok()), "both done: {a:?}");
    assert_eq!(
        a.len(),
        2,
        "the one sit and the walk off, each answered once: {a:?}"
    );
    assert!(*seq > 0);
    assert!(seated(&g.now(), member(0)), "seated by the same intent");
    g.world.stop();
}

/// #8941 item 3, measured: a whole-thing form (`sit_and_count` counts a card onto the pile as it seats, so it holds the whole table) whose
/// sit waits on a body standing still in its way keeps its reservation while it waits, as any run of it does on its way
/// to the seat. Another Soul's `sit_and_count` at the same table, at a seat free and out of that way, is refused
/// `thing-reserved` meanwhile, its words naming the one who waits and for how many seconds more at most, in plain
/// seconds (#8941: the rest of the 60 s wait), and to ask again then or once it is free; once the way clears and the
/// first is seated, the same ask is done.
#[test]
fn i8941_a_waiting_whole_thing_form_holds_its_thing_and_another_is_told_who_and_to_ask_again() {
    let mut g = Game::new(false);
    g.ok(1, "test:leave", 200);
    let by = Vec3::new(table_at().x + 620_000, 0, table_at().z + 520_000);
    let onto = g.all(vec![(1, "eden:walk", Some(ground()), point(by))], 400);
    assert!(onto[0].is_ok(), "{onto:?}");
    g.ok(0, "test:leave", 200);
    let walked = g.all(
        vec![(0, "eden:walk", Some(ground()), point(start_of(1)))],
        600,
    );
    assert!(walked[0].is_ok(), "{walked:?}");
    g.ok(2, "test:leave", 200);
    // The first asks; its sit waits on the one standing still in its way.
    let first = g.each_at(
        vec![(0, (0, "test:sit_and_count", Some(wheel()), BTreeMap::new()))],
        40,
    );
    assert!(
        first.is_empty(),
        "the first is held, not answered: {first:?}"
    );
    assert_eq!(
        g.events("souls:place-way-waits").len(),
        1,
        "the first waits"
    );
    // 2 s and 15 s into that wait, another asks for a place at the same table.
    let early = g.all_said(
        vec![(2, "test:sit_and_count", Some(wheel()), BTreeMap::new())],
        20,
    );
    let idle = g.each_at(Vec::new(), 240);
    assert!(idle.is_empty());
    let later = g.all_said(
        vec![(2, "test:sit_and_count", Some(wheel()), BTreeMap::new())],
        260,
    );
    println!("#8941 item 3: another's ask during the wait: at 2 s {early:?}; at 15 s {later:?}");
    // #8941: the words say for how long at most, in whole seconds: the rest of the wait (60 s from its start).
    let more = |why: &str| -> i64 {
        let n = why
            .split_once(" for at most ")
            .and_then(|(_, r)| r.split_once(" s more, "))
            .unwrap_or_else(|| panic!("says for how long: {why}"))
            .0;
        n.parse().unwrap()
    };
    for got in [&early[0], &later[0]] {
        let why = got.as_ref().expect_err("refused while the first waits");
        assert!(why.starts_with("thing-reserved: "), "{why}");
        assert!(
            why.contains(&replica::world_model::show(member(0)))
                && why.contains("while its sit waits on a body in its way"),
            "names the one who waits, and why: {why}"
        );
        assert!(
            why.contains("next: ask again then, or once it is free") && !why.contains("µs"),
            "plain seconds, and when to ask again: {why}"
        );
    }
    let (at_2, at_15) = (
        more(early[0].as_ref().unwrap_err()),
        more(later[0].as_ref().unwrap_err()),
    );
    assert!(
        (57..=60).contains(&at_2) && (44..=48).contains(&at_15),
        "the rest of the wait: {at_2} s, then {at_15} s"
    );
    // The one in the way walks off; the first is seated by its one ask; then the other's same ask is done.
    let off = g.all(
        vec![(1, "eden:walk", Some(ground()), point(start_of(0)))],
        800,
    );
    assert!(off[0].is_ok(), "{off:?}");
    assert!(
        seated(&g.now(), member(0)),
        "the first sits once the way is clear"
    );
    let after = g.all_said(
        vec![(2, "test:sit_and_count", Some(wheel()), BTreeMap::new())],
        400,
    );
    println!("#8941 item 3: the same ask after the first sat: {after:?}");
    assert!(after[0].is_ok(), "done once the table is free: {after:?}");
    assert!(seated(&g.now(), member(2)));
    g.world.stop();
}

/// The words of the receipt note each `souls:place-way-waits` holds (field 8).
fn way_words(g: &Game) -> Vec<String> {
    g.events("souls:place-way-waits")
        .iter()
        .map(|(_, f, _)| match f.get(&8) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            other => panic!("8: words: {other:?}"),
        })
        .collect()
}

/// The body each `souls:make-way` names as standing still (field 3), in the log's order.
fn told_to_move(g: &Game) -> Vec<Value> {
    g.events("souls:make-way")
        .into_iter()
        .map(|(_, f, _)| f.get(&3).cloned().expect("3: who stands still"))
        .collect()
}

/// Where each test below has the three stand as built: by the table's east seat with one still in its way (the first
/// two), or behind the sofa's first place with one still in its way.
fn at_the_table() -> [Vec3; 3] {
    let t = table_at();
    [
        start_of(1),
        Vec3::new(t.x + 620_000, 0, t.z + 520_000),
        start_of(2),
    ]
}
fn at_the_sofa() -> [Vec3; 3] {
    [
        Vec3::new(sofa_at().x - 500_000, 0, sofa_at().z + 1_000_000),
        Vec3::new(sofa_at().x - 200_000, 0, sofa_at().z + 520_000),
        start_of(2),
    ]
}

/// #8941, a waiter that moves during its wait: the first's `sit_and_count` (it holds the whole table) waits on the one standing still in its way; 2 s
/// on, the first walks off. The walk is done, and the sit, asked again from where the walk took it, is refused
/// `out-of-reach`, answered once; the table it held is let go then: another's is done at once. When the one in the way walks off after, the first is not seated by its
/// old ask, and nobody is told a second time.
#[test]
fn i8941_a_waiter_that_walks_off_mid_wait_lets_its_thing_go_and_is_never_seated_by_it() {
    let mut g = Game::standing(at_the_table(), Shut::Open);
    let off = Vec3::new(table_at().x + 2_500_000, 0, table_at().z - 1_500_000);
    let a = g.each_at(
        vec![
            (0, (0, "test:sit_and_count", Some(wheel()), BTreeMap::new())),
            (40, (0, "eden:walk", Some(ground()), point(off))),
        ],
        400,
    );
    println!("#8941 a: the sit, then the walk 2 s on: {a:?}");
    assert_eq!(
        g.events("souls:make-way").len(),
        1,
        "the one in the way told once"
    );
    assert_eq!(a.len(), 2, "each answered once: {a:?}");
    assert_eq!(
        a[0].1,
        Err("out-of-reach".to_owned()),
        "the sit, asked again where the walk took it, is refused: {a:?}"
    );
    assert!(a[1].1.is_ok(), "the walk is done: {a:?}");
    assert!(!seated(&g.now(), member(0)));
    let other = g.all(
        vec![(2, "test:sit_and_count", Some(wheel()), BTreeMap::new())],
        400,
    );
    assert!(other[0].is_ok(), "the table is let go: {other:?}");
    let gone = g.all(
        vec![(1, "eden:walk", Some(ground()), point(start_of(0)))],
        600,
    );
    assert!(gone[0].is_ok(), "{gone:?}");
    assert!(
        !seated(&g.now(), member(0)),
        "the old ask seats nobody once the way is clear"
    );
    assert_eq!(g.events("souls:make-way").len(), 1, "no second telling");
    assert_eq!(g.events("souls:place-way-waits").len(), 1, "no second note");
    g.world.stop();
}

/// #8941, a bare sit restarted mid-wait (the world restarts while it waits): nothing is resumed. Once the one in the
/// way has walked off, the old ask moves nobody onto the sofa and nobody is told a second time; a new ask is done.
#[test]
fn i8941_a_bare_sit_restarted_mid_wait_leaves_no_wait_and_no_second_telling() {
    let mut g = Game::standing(at_the_sofa(), Shut::Open);
    let a = g.each_at(
        vec![(0, (0, "eden:sit", Some(sofa()), BTreeMap::new()))],
        200,
    );
    assert!(a.is_empty(), "the sit waits, unanswered: {a:?}");
    assert_eq!(g.events("souls:make-way").len(), 1, "told once");
    assert_eq!(g.events("souls:place-way-waits").len(), 1, "noted once");
    let moved = |g: &Game| {
        g.events("souls:form-move")
            .iter()
            .filter(|(n, _, _)| *n == member(0))
            .count()
    };
    let before = moved(&g);
    g = g.reopen();
    let off = g.all(
        vec![(1, "eden:walk", Some(ground()), point(start_of(0)))],
        800,
    );
    assert!(off[0].is_ok(), "the one in the way walks off: {off:?}");
    let left = at(&g.now(), member(0));
    println!(
        "#8941 b: form-moves of the first before {before}, after {}; at {left:?}",
        moved(&g)
    );
    assert_eq!(moved(&g), before, "no sit of the old ask after the restart");
    assert_eq!(g.events("souls:make-way").len(), 1, "no second telling");
    assert_eq!(g.events("souls:place-way-waits").len(), 1, "no second note");
    let again = g.all(vec![(0, "eden:sit", Some(sofa()), BTreeMap::new())], 400);
    assert!(again[0].is_ok(), "a new ask is done: {again:?}");
    assert!(moved(&g) > before, "and moves the body");
    g.world.stop();
}

/// #8941, two still bodies on the form path: both stand in the way of the first's `sit_in` at the table's east seat,
/// one at its stand point and one nearer the seat. One is named and told; once it walks off the other is what is in
/// the way: it is told once too, by the same clock (field 5 the same), and the one who waits is told again, naming it.
/// With both gone the same ask seats the first.
#[test]
fn i8941_two_still_bodies_in_a_form_sits_way_are_each_told_once_by_one_clock() {
    let t = table_at();
    let mut starts = at_the_table();
    // Inside the table's outline, as the first is: no walk reaches there, so both stand there as built.
    starts[2] = Vec3::new(t.x + 760_000, 0, t.z + 200_000);
    let mut g = Game::standing(starts, Shut::Open);
    let first = g.each_at(
        vec![(0, (0, "test:sit_in", Some(wheel()), BTreeMap::new()))],
        40,
    );
    let named = told_to_move(&g);
    let r = g.now();
    println!(
        "#8941 c: {first:?}; told {named:?}; words {:?}; at {:?} {:?} {:?}",
        way_words(&g),
        at(&r, member(0)),
        at(&r, member(1)),
        at(&r, member(2))
    );
    assert!(first.is_empty(), "held: {first:?}");
    assert_eq!(named.len(), 1, "one told: {named:?}");
    let (one, two) = if named[0] == member(1).to_value() {
        (1, 2)
    } else {
        assert_eq!(named[0], member(2).to_value());
        (2, 1)
    };
    let away = |k: usize| Vec3::new(t.x - 2_500_000, 0, t.z + 2_000_000 * (k as i64 - 1));
    let off = g.all(
        vec![(one, "eden:walk", Some(ground()), point(away(one)))],
        600,
    );
    assert!(off[0].is_ok(), "{off:?}");
    assert!(
        !seated(&g.now(), member(0)),
        "still held: the other is in the way"
    );
    let named = told_to_move(&g);
    let words = way_words(&g);
    println!("#8941 c: then told {named:?}; words {words:?}");
    assert_eq!(
        named,
        vec![member(one).to_value(), member(two).to_value()],
        "each told once"
    );
    let ends: Vec<_> = g
        .events("souls:make-way")
        .into_iter()
        .map(|(_, f, _)| f.get(&5).cloned())
        .collect();
    assert_eq!(ends[0], ends[1], "one clock");
    assert_eq!(words.len(), 2, "the one who waits told again");
    assert!(
        words[1].contains(&replica::world_model::show(member(two))),
        "{words:?}"
    );
    let off = g.all(
        vec![(two, "eden:walk", Some(ground()), point(away(two)))],
        800,
    );
    assert!(off[0].is_ok(), "{off:?}");
    assert!(seated(&g.now(), member(0)), "seated by its one ask");
    assert_eq!(told_to_move(&g).len(), 2, "each once in all");
    g.world.stop();
}

/// #8941, the hiding branch through a real closed kind, on both sit paths: the open ground is in a closed locker the
/// one who sits owns (`Game::standing`), so it sees all as before while the one standing still in its way may not see
/// it, and the closed kinds' one rule keeps the two from each other. The sit waits as before; no `souls:make-way` is
/// written, the receipt's note says "somebody", and so does the 60 s refusal (`place-way-taken`), never the body's
/// name. The same world without the locker names it in both and tells it once: the control that the branch, not the
/// words alone, is what is reached.
///
/// On the bare path a body hidden when first named counts as told for that wait although no make-way was written: were
/// the two to see each other later in the same wait, it would not be told then. That fails closed (nobody learns of a
/// body it may not see); it is noted here, not changed.
///
/// #9344: a private house hides nobody in it. The same two are named to each other, in the note, the refusal and the
/// make-way alike, whoever owns it: a third, the one who sits, or the one in the way.
#[test]
fn i8941_a_body_kept_from_the_one_who_sits_is_never_named_on_either_path() {
    let name = replica::world_model::show(member(1));
    for (what, starts, verb, thing) in [
        ("bare", at_the_sofa(), "eden:sit", sofa()),
        ("form", at_the_table(), "test:sit_in", wheel()),
    ] {
        for (hidden, shut) in [
            (false, Shut::Open),
            (true, Shut::GroundIn(0)),
            (false, Shut::House(2)),
            (false, Shut::House(0)),
            (false, Shut::House(1)),
        ] {
            let mut g = Game::standing(starts, shut);
            let a = g.all_said(vec![(0, verb, Some(thing), BTreeMap::new())], 1_300);
            let words = way_words(&g);
            let told = told_to_move(&g);
            println!("#8941 d {what} hidden {hidden}: {a:?}; note {words:?}; told {told:?}");
            let why = a[0].as_ref().expect_err("refused at the bound");
            assert!(
                why.starts_with("place-way-taken: "),
                "{what} {hidden}: {why}"
            );
            assert_eq!(words.len(), 1, "{what} {hidden}: noted once");
            if hidden {
                assert!(
                    told.is_empty(),
                    "{what}: nobody told of a body it may not see"
                );
                for w in [why, &words[0]] {
                    assert!(
                        w.contains("somebody") && !w.contains(&name),
                        "{what}: the hidden body unnamed: {w}"
                    );
                }
            } else {
                assert_eq!(told, vec![member(1).to_value()], "{what}: told once");
                for w in [why, &words[0]] {
                    assert!(w.contains(&name), "{what}: named on the open ground: {w}");
                }
            }
            assert!(!seated(&g.now(), member(0)));
            g.world.stop();
        }
    }
}

/// #8941: a make-way's place (field 6) is public and logged, so it is left out when the floor of that place, or the
/// thing it is a place of, is a closed container or in one (`Closed::holds`); and so is the thing (field 4) when it is
/// so. The entry is still written, with the rest, as both bodies see each other. Three worlds, a bare sit to the sofa through one standing still in its way: all open
/// (the control: field 6 is there); the ground itself a closed locker both players own (a floor that is one, which
/// `Closed::hides` alone missed); the sofa itself a closed locker the one who sits owns, on the open ground. The last
/// answers whether a seat inside a closed container is reached from a floor outside it: it is (the sit waits there as on
/// any sofa), since only a thing inside a closed container is refused, not the places of one that is itself closed.
#[test]
fn i8941_a_make_ways_place_is_left_out_when_its_floor_or_thing_is_closed() {
    for (what, shut, shown, named) in [
        ("open", Shut::Open, true, true),
        (
            "the ground a closed locker",
            Shut::GroundIs(&[0, 1]),
            false,
            true,
        ),
        ("the sofa a closed locker", Shut::SofaIs(0), false, false),
    ] {
        let mut g = Game::standing(at_the_sofa(), shut);
        let a = g.each_at(
            vec![(0, (0, "eden:sit", Some(sofa()), BTreeMap::new()))],
            60,
        );
        let told = g.events("souls:make-way");
        println!(
            "#8941 field 6, {what}: {a:?}; told {told:?}; note {:?}",
            way_words(&g)
        );
        assert!(a.is_empty(), "{what}: the sit waits: {a:?}");
        assert_eq!(told.len(), 1, "{what}: the one in the way told once");
        let f = &told[0].1;
        assert_eq!(f.get(&3), Some(&member(1).to_value()), "{what}: 3");
        assert!(f.get(&5).is_some(), "{what}: 5, until");
        assert_eq!(f.get(&6).is_some(), shown, "{what}: 6, the place: {f:?}");
        // 4, the thing, by the same rule: a closed thing is not named (its node is the sofa's, so the open worlds,
        // where the sofa is no node of the tree, still name it).
        assert_eq!(
            f.get(&4),
            named.then(|| sofa().to_value()).as_ref(),
            "{what}: 4, the thing: {f:?}"
        );
        g.world.stop();
    }
}

/// #8853 rule 2, the bound: the one in the way never moves. The sit waits 60 s from when it was first held, then is
/// refused `place-way-taken` as it was at once before, answered once, never seated.
#[test]
fn i8853_a_sit_whose_way_stays_taken_is_refused_after_a_minute() {
    let mut g = Game::new(false);
    g.ok(1, "test:leave", 200);
    let by = Vec3::new(table_at().x + 620_000, 0, table_at().z + 520_000);
    let onto = g.all(vec![(1, "eden:walk", Some(ground()), point(by))], 400);
    assert!(onto[0].is_ok(), "{onto:?}");
    let back = g.all(vec![(0, "test:leave", Some(wheel()), BTreeMap::new())], 200);
    assert!(back[0].is_ok(), "{back:?}");
    let walked = g.all(
        vec![(0, "eden:walk", Some(ground()), point(start_of(1)))],
        600,
    );
    assert!(walked[0].is_ok(), "{walked:?}");
    // 55 s on (ticks of 50 ms) the one in the way is sent to where it already stands, and stays; by 70 s the sit is
    // refused.
    let sit = (0, "test:sit_in", Some(wheel()), BTreeMap::new());
    let stay = (1, "eden:walk", Some(ground()), point(by));
    let a = g.one_then(sit, 1_100, stay, 300);
    println!("#8853 after 70 s: {a:?}");
    let sat: Vec<_> = a.iter().filter(|(k, _)| *k == 0).collect();
    assert_eq!(sat.len(), 1, "answered once: {a:?}");
    assert_eq!(sat[0].1, Err("place-way-taken".to_owned()), "{a:?}");
    assert_eq!(g.events("souls:make-way").len(), 1, "told once");
    assert_eq!(g.events("souls:place-way-waits").len(), 1, "noted once");
    assert!(
        !seated(&g.now(), member(0)),
        "never seated through the body in its way"
    );
    g.world.stop();
}

/// #8853 rule 2, a restart during the wait: nothing is resumed. The held sit's run is ended by the restart, so no wait
/// remains: once the one in the way has walked off nobody is seated without a new ask, and nobody is told a second
/// time; a new ask, the way clear, is done.
#[test]
fn i8853_a_restart_during_the_wait_leaves_no_wait_and_no_second_telling() {
    let mut g = Game::new(false);
    g.ok(1, "test:leave", 200);
    let by = Vec3::new(table_at().x + 620_000, 0, table_at().z + 520_000);
    let onto = g.all(vec![(1, "eden:walk", Some(ground()), point(by))], 400);
    eprintln!("#8853 restart: onto {onto:?}");
    let back = g.all(vec![(0, "test:leave", Some(wheel()), BTreeMap::new())], 200);
    assert!(back[0].is_ok(), "{back:?}");
    let walked = g.all(
        vec![(0, "eden:walk", Some(ground()), point(start_of(1)))],
        600,
    );
    eprintln!("#8853 restart: walked {walked:?}");
    // The sit is asked and held; 5 s on the one in the way is sent to where it stands, and stays.
    let sit = (0, "test:sit_in", Some(wheel()), BTreeMap::new());
    let stay = (1, "eden:walk", Some(ground()), point(by));
    let a = g.one_then(sit, 100, stay, 40);
    println!("#8853 restart: before it {a:?}");
    assert!(a.iter().all(|(k, _)| *k != 0), "the sit still waits: {a:?}");
    assert_eq!(g.events("souls:make-way").len(), 1, "told once");
    g = g.reopen();
    let off = g.all(
        vec![(1, "eden:walk", Some(ground()), point(start_of(0)))],
        600,
    );
    assert!(off[0].is_ok(), "the one in the way walks off: {off:?}");
    assert!(
        !seated(&g.now(), member(0)),
        "no wait remains: not seated without a new ask"
    );
    assert_eq!(g.events("souls:make-way").len(), 1, "no second telling");
    assert_eq!(g.events("souls:place-way-waits").len(), 1, "no second note");
    let ends: Vec<String> = g
        .events("souls:form-ended")
        .iter()
        .filter_map(|(_, f, _)| match f.get(&3) {
            Some(Value::Bytes(b)) => Some(String::from_utf8_lossy(b).into_owned()),
            _ => None,
        })
        .collect();
    println!("#8853 restart: form endings {ends:?}");
    assert!(
        ends.iter().any(|e| e.ends_with("restart")),
        "the held sit's run ended by the restart: {ends:?}"
    );
    g.ok(0, "test:sit_in", 400);
    assert!(seated(&g.now(), member(0)), "a new ask is done");
    g.world.stop();
}

/// #8853 rule 2, the bare sit, served: one stands still beside the line into the sofa's first place, 300 mm from it and
/// nearer the place; the next stands 900 mm in front of the place and sits. The sit is not refused: it waits, noted
/// once in its receipt; the one in the way is told once; 10 s on that one walks off, and the same intent's sit is done.
#[test]
fn i8853_a_bare_sit_behind_a_still_body_waits_and_is_done_once_it_walks_off() {
    let mut g = Game::new(false);
    g.ok(1, "test:leave", 200);
    let by = Vec3::new(sofa_at().x - 200_000, 0, sofa_at().z + 520_000);
    let onto = g.all(vec![(1, "eden:walk", Some(ground()), point(by))], 600);
    println!(
        "#8853 bare: onto {onto:?}, at {:?}",
        at(&g.now(), member(1))
    );
    let back = g.all(vec![(0, "test:leave", Some(wheel()), BTreeMap::new())], 200);
    assert!(back[0].is_ok(), "{back:?}");
    let behind = Vec3::new(sofa_at().x - 500_000, 0, sofa_at().z + 1_000_000);
    let walked = g.all(vec![(0, "eden:walk", Some(ground()), point(behind))], 600);
    println!(
        "#8853 bare: behind {walked:?}, at {:?}",
        at(&g.now(), member(0))
    );
    let a = g.one_then(
        (0, "eden:sit", Some(sofa()), BTreeMap::new()),
        200,
        (1, "eden:walk", Some(ground()), point(start_of(0))),
        800,
    );
    let told = g.events("souls:make-way");
    let waits = g.events("souls:place-way-waits");
    println!("#8853 bare: answers {a:?}; told {told:?}; waits {waits:?}");
    assert_eq!(told.len(), 1, "the one in the way is told once: {told:?}");
    let (node, f, _) = &told[0];
    assert_eq!(*node, member(0), "written on the one who waits");
    assert_eq!(
        f.get(&3),
        Some(&member(1).to_value()),
        "3: who stands still"
    );
    assert_eq!(f.get(&4), Some(&sofa().to_value()), "4: the thing");
    assert_eq!(waits.len(), 1, "the one who waits is told once: {waits:?}");
    assert_eq!(a.len(), 2, "each answered once: {a:?}");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "both done: {a:?}");
    // The sit's own answer is its proof here: this game's tree holds no sofa node for the body to be read under (only
    // the sofa's places are registered with the bodies).
    let sat = a.iter().find(|(k, _)| *k == 0).expect("the sit's answer");
    assert!(sat.1.is_ok(), "the same intent's sit is done: {a:?}");
    g.world.stop();
}

/// #9020: a queue's own entries are public and logged, so they name a thing that is a closed container, or in one, no
/// more than its head's make-way does (#8941, #8995). On the sofa's world, the first queues for the sofa to sit, the
/// second standing still in its way: the head waits (`souls:order-waits`) and the one in its way is told
/// (`souls:make-way`); then the second walks off and the head takes the seat (`souls:order-take`, its order done). Open (the control),
/// each names the sofa: the wait's field 2 and its words, the make-way's 4, the take's 2. The sofa a closed locker the
/// one who queues owns: none of them does, no make-way carries the place, and the wait's words still say who stands in
/// the way.
#[test]
fn i9020_a_queue_heads_entries_name_no_thing_in_a_closed_container() {
    for (what, shut, named) in [
        ("open", Shut::Open, true),
        ("the sofa a closed locker", Shut::SofaIs(0), false),
    ] {
        let mut g = Game::standing(at_the_sofa(), shut);
        // The world's places are read in its first ticks: a queue asked then would find its seat not yet free.
        g.all(Vec::new(), 20);
        let queued = g.queue(0, sofa(), "eden:sit", 120, 200);
        let r = g.now();
        println!(
            "#9020 {what}: head at {:?}, in its way at {:?}",
            at(&r, member(0)),
            at(&r, member(1))
        );
        let waits = g.events("souls:order-waits");
        let told = g.events("souls:make-way");
        println!("#9020 {what}: queued {queued:?}; waits {waits:?}; told {told:?}");
        assert!(
            queued.iter().all(Result::is_ok),
            "{what}: the queue: {queued:?}"
        );
        assert_eq!(waits.len(), 1, "{what}: the head waits once: {waits:?}");
        let w = &waits[0].1;
        assert_eq!(
            w.get(&2),
            named.then(|| sofa().to_value()).as_ref(),
            "{what}: the wait's 2, the thing: {w:?}"
        );
        let words = match w.get(&4) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            other => panic!("{what}: 4, words: {other:?}"),
        };
        let sofa_named = replica::world_model::show(sofa());
        assert_eq!(
            words.contains(&sofa_named),
            named,
            "{what}: the wait's words name the sofa only when open: {words}"
        );
        assert!(
            words.starts_with(&format!(
                "{}stands in the way",
                if named {
                    format!("{sofa_named}: {} ", replica::world_model::show(member(1)))
                } else {
                    format!("{} ", replica::world_model::show(member(1)))
                }
            )),
            "{what}: who stands in the way: {words}"
        );
        assert_eq!(told.len(), 1, "{what}: the one in the way told once");
        let f = &told[0].1;
        assert_eq!(f.get(&3), Some(&member(1).to_value()), "{what}: 3");
        assert_eq!(
            f.get(&4),
            named.then(|| sofa().to_value()).as_ref(),
            "{what}: the make-way's 4: {f:?}"
        );
        assert_eq!(
            f.get(&6).is_some(),
            named,
            "{what}: the make-way's 6: {f:?}"
        );
        let off = g.all(
            vec![(1, "eden:walk", Some(ground()), point(start_of(1)))],
            400,
        );
        assert!(off[0].is_ok(), "{what}: walked off: {off:?}");
        let took = g.events("souls:order-take");
        println!("#9020 {what}: took {took:?}");
        assert_eq!(took.len(), 1, "{what}: the head takes the seat once");
        assert_eq!(
            took[0].1.get(&2),
            named.then(|| sofa().to_value()).as_ref(),
            "{what}: the take's 2: {:?}",
            took[0].1
        );
        // The take ends the head's order, done.
        let ended = g.events("souls:order-ended");
        assert!(
            ended
                .iter()
                .any(|(_, f, _)| f.get(&2) == Some(&Value::Text(name(sim::orders::DONE)))),
            "{what}: the head's order is done: {ended:?}"
        );
        g.world.stop();
    }
}

/// #9055: an order's own record (`souls:order`: its 3 and its intent, 6, name the thing) names a thing in a closed
/// container to its own Soul alone. On the sofa's world of #9020, the first queues for the sofa to sit, the second
/// standing still in its way. Open (the control), the record is for everyone; the sofa a closed locker the first owns,
/// it is for the queueing body, and the world's log keeps it whole: the public stream and another Soul's view of the log
/// leave it out (#9076). The world then restarts on its log while the head
/// waits: the order is handed back from that record, and once the second walks off the head takes the seat, its
/// order done.
#[test]
fn i9055_a_queues_record_is_its_own_bodys_where_its_thing_is_closed_and_a_restart_keeps_it() {
    for (what, shut, named) in [
        ("open", Shut::Open, true),
        ("the sofa a closed locker", Shut::SofaIs(0), false),
    ] {
        let mut g = Game::standing(at_the_sofa(), shut);
        g.all(Vec::new(), 20);
        let queued = g.queue(0, sofa(), "eden:sit", 120, 200);
        assert!(
            queued.iter().all(Result::is_ok),
            "{what}: the queue: {queued:?}"
        );
        let records = g.events("souls:order");
        assert_eq!(records.len(), 1, "{what}: one record: {records:?}");
        assert_eq!(
            records[0].1.get(&3),
            Some(&sofa().to_value()),
            "{what}: the world keeps the record whole"
        );
        let audience = if named {
            Audience::Everyone
        } else {
            Audience::Of(member(0))
        };
        assert_eq!(
            g.audiences("souls:order"),
            vec![(member(0), audience)],
            "{what}: who the record is for"
        );
        // #9076: the public stream (everyone's view), the queueing Soul's own audience's view and another Soul's.
        let seen = g.seen(
            "souls:order",
            &[
                Audience::Everyone,
                Audience::Of(member(0)),
                Audience::Of(member(1)),
            ],
        );
        let want = if named { [1, 0, 0] } else { [0, 1, 0] };
        assert_eq!(seen, want, "{what}: the record in each view");
        assert_eq!(g.events("souls:order-waits").len(), 1, "{what}: it waits");
        g = g.reopen();
        let off = g.all(
            vec![(1, "eden:walk", Some(ground()), point(start_of(1)))],
            400,
        );
        assert!(off[0].is_ok(), "{what}: walked off: {off:?}");
        let took = g.events("souls:order-take");
        println!("#9055 {what}: took {took:?}");
        assert_eq!(
            took.len(),
            1,
            "{what}: the head takes the seat once, after the restart"
        );
        let ended = g.events("souls:order-ended");
        assert!(
            ended
                .iter()
                .any(|(_, f, _)| f.get(&2) == Some(&Value::Text(name(sim::orders::DONE)))),
            "{what}: the head's order is done: {ended:?}"
        );
        assert_eq!(
            g.events("souls:order").len(),
            1,
            "{what}: handed back from its record, not written again"
        );
        g.world.stop();
    }
}

/// `k`'s act `verb` at `table` is refused and moves no card; the words it is refused with.
fn refused_at(g: &mut Game, k: usize, verb: &str, table: Id) -> String {
    let was = cards(&g.now());
    let mut a = g.all_said(vec![(k, verb, Some(table), BTreeMap::new())], 200);
    let why = a.remove(0).expect_err("refused");
    println!("#8934 {verb}: {why}");
    assert_eq!(cards(&g.now()), was, "{verb}: nothing moved");
    why
}

/// #8934, the design's "a hand from a second table at a full pack": one who left the first table holding two cards (the
/// pack had no room for them) comes to a second table whose pack is full. `give_back` there is refused, as the full pack
/// has no room, and the way it names works: it sits in with the hand it holds (#9210: a seat asks nothing of the
/// hands), and draws no second.
#[test]
fn i8934_a_hand_from_a_second_table_at_a_full_pack_is_kept_and_sat_in_with() {
    let mut g = Game::two_tables(BTreeMap::from([
        (28, Value::Uint(50)),
        (30, Value::Uint(4)),
    ]));
    g.sit(0, 200);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:leave", 200);
    let kept = held_by(&g.now(), member(0));
    assert_eq!(kept.len(), 1, "it left holding a hand");
    assert_eq!(count(&g.now(), kept[0], 28, 0), 2, "of two cards");
    let other = second_table();
    let back = refused_at(&mut g, 0, "test:give_back", other);
    assert!(back.starts_with("no_room: "), "{back}");
    assert!(back.contains("sit in with it to play them"), "{back}");
    let a = g.all(vec![(0, "test:sit_in", Some(other), BTreeMap::new())], 400);
    assert!(a[0].is_ok(), "the step told: {a:?}");
    let why = refused_at(&mut g, 0, "test:draw_a_hand", other);
    assert!(why.starts_with("holding_kind: "), "{why}");
    let r = g.now();
    let t = r.tree();
    let on = t
        .handle(member(0))
        .and_then(|h| t.node(h))
        .expect("the body");
    assert_eq!(on.parent(), Some(other), "seated at the second table");
    assert_eq!(held_by(&r, member(0)), kept, "with the hand it holds");
    assert_eq!(count(&r, other, 28, 52), 52, "and none drawn");
    g.world.stop();
}

/// #9210: four set off for the card table from 21 m within one second, as four told "cards at eight" do. All four are
/// seated by their one ask, each draws a hand, and a round is dealt and played round the table. While `sit_in` dealt the
/// hand itself it held the whole table for the walk: the first to ask got its seat and the other three were refused
/// `thing-reserved`. The same four by `sit_and_count`, which still does more than seat, are the control: one seated,
/// three refused by that name.
#[test]
fn i9210_four_who_set_off_for_the_card_table_together_are_all_seated_and_play() {
    let t = table_at();
    let far = || -> Vec<Vec3> {
        (0..4)
            .map(|k| Vec3::new(t.x - 2_250_000 + k * 1_500_000, 0, t.z - 21_000_000))
            .collect()
    };
    let come = |verb: &'static str| {
        let mut g = Game::from(far());
        let sent = (0..4)
            .map(|k| (5 * k as i64, (k, verb, Some(wheel()), BTreeMap::new())))
            .collect();
        // 21 m at a walk and a way round the table: under a minute.
        let a = g.each_at(sent, 1_200);
        println!("#9210 {verb}: {a:?}");
        assert_eq!(a.len(), 4, "each answered once: {a:?}");
        (g, a)
    };
    let (g, a) = come("test:sit_and_count");
    let no: Vec<_> = a.iter().filter_map(|(_, r)| r.as_ref().err()).collect();
    assert_eq!(no.len(), 3, "the control: {a:?}");
    assert!(no.iter().all(|e| *e == "thing-reserved"), "{no:?}");
    g.world.stop();

    let (mut g, a) = come("test:sit_in");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "none refused: {a:?}");
    let r = g.now();
    for k in 0..4 {
        assert!(seated(&r, member(k)), "{k} is seated");
    }
    let draws = (0..4)
        .map(|k| (k, "test:draw_a_hand", Some(wheel()), BTreeMap::new()))
        .collect();
    let drawn = g.all(draws, 60);
    assert!(drawn.iter().all(Result::is_ok), "all draw: {drawn:?}");
    let r = g.now();
    assert_eq!(count(&r, wheel(), 28, 52), 32, "four hands of five");
    g.ok(0, "test:deal", 20);
    let turn = |g: &Game| {
        let r = g.now();
        (0..4)
            .find(|k| link_of(&r, wheel(), ":turn", member(*k)).is_some())
            .expect("somebody's turn")
    };
    let mut played = Vec::new();
    for _ in 0..4 {
        let k = turn(&g);
        play(&mut g, k);
        played.push(k);
    }
    played.sort_unstable();
    assert_eq!(played, vec![0, 1, 2, 3], "each played once");
    assert_eq!(count(&g.now(), wheel(), 30, 0), 4, "four cards down");
    g.world.stop();
}

/// #9210: a Soul comes to the table in the middle of a round. It sits in; when the turn comes to it, a play
/// with no cards is refused, naming the draw, and with a hand drawn it plays.
#[test]
fn i9210_one_who_sits_in_during_a_round_draws_its_hand_and_plays_in_turn() {
    let mut g = Game::empty(false);
    g.sit(0, 200);
    g.ok(0, "test:deal", 20);
    g.ok(1, "test:sit_in", 400);
    assert_eq!(cards(&g.now()), (47, 0, [5, 0, 0]), "a seat, no cards yet");
    g.ok(0, "test:play_card", 60);
    assert_eq!(
        holders(&g.now(), ":turn"),
        vec![1],
        "the turn is the new one's"
    );
    let why = refused(&mut g, 1, "test:play_card");
    assert!(
        why.starts_with("not_holding_kind: ") && why.contains("draw_a_hand takes five"),
        "{why}"
    );
    g.ok(1, "test:draw_a_hand", 20);
    g.ok(1, "test:play_card", 60);
    assert_eq!(cards(&g.now()), (42, 2, [4, 4, 0]), "both played");
    all_there(&g, "one came in during the round");
    g.world.stop();
}

/// #9298: the table, as shipped, names the Soul who must take the pile. Three play two rounds in a row: at three cards down
/// `play_card` is refused, naming the act for the fourth, and that act is refused before then; the fourth card leaves
/// the turn with the one who played it, whose card is on top. Before, the turn went on to a Soul who could do nothing.
/// Only that one can take the pile, also after a restart, and when it leaves instead both marks go to the next player,
/// who does.
#[test]
fn i9298_the_fourth_card_keeps_the_turn_with_the_one_who_takes_the_pile() {
    let mut g = Game::shipped();
    let marks = |g: &Game| (holders(&g.now(), ":turn"), holders(&g.now(), ":top"));
    // The first round, 0 dealing: 0, 1, 2 and 0 play.
    g.ok(0, "test:deal", 20);
    for k in [0, 1, 2] {
        if k == 1 {
            // Asked too early, the answer alone says what is missing, what to do and whose turn it is.
            let why = refused(&mut g, 0, "test:take_the_pile");
            let turn = format!(
                "play_card and play_fourth_card, which are for its turn ({})",
                replica::world_model::show(member(1))
            );
            assert!(why.contains("play yours when the turn is yours"), "{why}");
            assert!(why.contains(&turn), "{why}");
        }
        let why = refused(&mut g, k, "test:play_fourth_card");
        assert!(
            why.starts_with("field_differs: ") && why.contains("with fewer than three down"),
            "{why}"
        );
        g.ok(k, "test:play_card", 60);
    }
    let why = refused(&mut g, 0, "test:play_card");
    assert!(
        why.starts_with("field_differs: ") && why.contains("play_fourth_card"),
        "{why}"
    );
    g.ok(0, "test:play_fourth_card", 60);
    assert_eq!(marks(&g), (vec![0], vec![0]), "its turn, its card on top");
    g = g.reopen();
    assert_eq!(marks(&g), (vec![0], vec![0]), "after a restart");
    for k in [1, 2] {
        refused(&mut g, k, "test:take_the_pile");
    }
    for verb in ["test:play_card", "test:play_fourth_card"] {
        let why = refused(&mut g, 0, verb);
        assert!(why.contains("(take_the_pile)"), "{verb}: {why}");
    }
    g.ok(0, "test:take_the_pile", 20);
    assert_eq!(marks(&g), (vec![], vec![]), "the round is over");

    // The second, 1 dealing: 1, 2, 0 and 1 play, and 1 leaves with the pile not taken.
    g.ok(1, "test:deal", 20);
    for k in [1, 2, 0, 1] {
        play(&mut g, k);
    }
    assert_eq!(marks(&g), (vec![1], vec![1]), "the second round");
    g.ok(1, "test:leave", 200);
    assert_eq!(marks(&g), (vec![2], vec![2]), "both to the next player");
    refused(&mut g, 0, "test:take_the_pile");
    g.ok(2, "test:take_the_pile", 20);
    g.ok(0, "test:deal", 20);
    all_there(&g, "two rounds in a row");
    g.world.stop();
}
