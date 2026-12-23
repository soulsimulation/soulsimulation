//! #9214: an act at a thing while a Soul is still on its way to a place of it, on a served world (lockstep, 50 ms a
//! tick), with content's band and card table (`table_leave.rs`). A leader calls and counts in a tune while three
//! listeners walk to their seats and two players come in; a round of cards goes on while a guest walks up from 40 m. An
//! act that could make the walk end wrong waits, and says who walks and for about how long. A need of the thing that no
//! longer holds as the walker gets there ends its act with the reason, nothing of it done.
//! An act already let in is held to the same: what it needs of the thing is asked again as its effects land, when
//! another has changed it since, so a slow one writes nothing on needs that no longer hold.
//! `cargo test -p worldd --test acts act_while_walked -- --nocapture`.
use super::table_leave::{Game, One, band, band_at, held_by, member, seated, start_of, table_at};
use super::*;

/// Named arguments as an intent carries them.
pub(super) fn args(named: &[(&str, &str)]) -> BTreeMap<u64, Value> {
    let bytes = |t: &str| Value::Bytes(t.as_bytes().to_vec());
    let pairs = named
        .iter()
        .map(|(k, v)| Value::Array(vec![bytes(k), bytes(v)]));
    BTreeMap::from([(1, Value::Array(pairs.collect()))])
}

/// How many of the first `n` members hold link `ty` of `thing`.
pub(super) fn linked(r: &Replica, thing: Id, ty: &str, n: usize) -> usize {
    (0..n)
        .filter(|k| link_of(r, thing, ty, member(*k)).is_some())
        .count()
}

/// Field `n` of `thing`, by its number.
fn field(r: &Replica, thing: Id, n: u64) -> Option<Value> {
    let t = r.tree();
    let node = t.handle(thing).and_then(|h| t.node(h))?;
    node.fields().get(&n).cloned()
}

/// A band of six: the leader (0) by the stand, a player (1) near it and one (2) 25 m off, three listeners 20 m off.
/// The tune is called and counted in while the listeners and the far player walk; every one of the six gets in.
#[test]
fn i9214_a_tune_is_called_while_the_listeners_walk_to_their_seats() {
    let (b, t) = (band_at(), table_at());
    let at = |x: i64, z: i64| Vec3::new(b.x + x, 0, b.z + z);
    let mut starts = vec![
        at(0, -3_000_000),
        at(-3_000_000, 0),
        at(-1_000_000, -25_000_000),
    ];
    starts.extend((0..3).map(|k| Vec3::new(t.x + k * 1_500_000, 0, t.z - 20_000_000)));
    let mut g = Game::band(starts);
    let on = |k, verb, a| (k, verb, Some(band()), a);
    let none = BTreeMap::new;
    let a = g.all(vec![on(0, "test:join_leader", none())], 200);
    assert!(a[0].is_ok(), "the leader: {a:?}");
    let a = g.each_at(
        vec![
            (0, on(3, "test:join_listener", none())),
            (4, on(4, "test:join_listener", none())),
            (8, on(5, "test:join_listener", none())),
            (12, on(2, "test:join_player", none())),
            (40, on(0, "test:call_tune", args(&[("tune", "waltz")]))),
            (60, on(1, "test:join_player", none())),
            (80, on(0, "test:count_in", none())),
        ],
        1_000,
    );
    println!("#9214 the band: {a:?}");
    assert_eq!(a.len(), 7, "each answered once: {a:?}");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "none refused: {a:?}");
    // The band's `tune` (28) and `playing` (29) as each part of the log leaves them, and who listens then.
    let seen = g.after_each_part(|r| {
        (
            field(r, band(), 28).is_some(),
            linked(r, band(), ":listener", 6),
            linked(r, band(), ":player", 6),
        )
    });
    assert!(
        seen.iter().any(|(called, l, _)| *called && *l == 0),
        "called while all three listeners walked"
    );
    let r = g.now();
    assert_eq!(linked(&r, band(), ":listener", 6), 3, "three listen");
    assert_eq!(linked(&r, band(), ":player", 6), 2, "two play");
    for k in 3..6 {
        assert!(seated(&r, member(k)), "{k} sits");
    }
    g.world.stop();
}

/// Two play a round of cards while a third walks up from 40 m: four cards are down before it sits, none refused, and
/// it sits, draws and has its hand.
#[test]
fn i9214_a_round_goes_on_while_a_guest_walks_up() {
    let t = table_at();
    let far = Vec3::new(t.x, 0, t.z - 40_000_000);
    let mut g = Game::from(vec![start_of(0), start_of(1), far]);
    g.sit(0, 200);
    g.sit(1, 200);
    g.ok(0, "test:deal", 20);
    let at = |k, verb| (k, verb, Some(wheel()), BTreeMap::new());
    let a = g.each_at(
        vec![
            (0, at(2, "test:sit_in")),
            (20, at(0, "test:play_card")),
            (80, at(1, "test:play_card")),
            (140, at(0, "test:play_card")),
            (200, at(1, "test:play_fourth_card")),
        ],
        800,
    );
    println!("#9214 the round: {a:?}");
    assert_eq!(a.len(), 5, "each answered once: {a:?}");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "none refused: {a:?}");
    let pile = |r: &Replica| match field(r, wheel(), 30) {
        Some(Value::Uint(n)) => n,
        _ => 0,
    };
    let seen = g.after_each_part(|r| (pile(r), linked(r, wheel(), ":player", 3)));
    assert!(
        seen.contains(&(4, 2)),
        "four cards down while the third walks: {seen:?}"
    );
    assert!(seated(&g.now(), member(2)), "the guest sits");
    g.ok(2, "test:draw_a_hand", 20);
    assert_eq!(held_by(&g.now(), member(2)).len(), 1, "it has its hand");
    g.world.stop();
}

/// The words `k`'s act `verb` at the table is refused with, the world run `ticks` on.
fn refused(g: &mut Game, k: usize, verb: &str, ticks: i64) -> String {
    let mut a = g.all_said(vec![(k, verb, Some(wheel()), BTreeMap::new())], ticks);
    let why = a.remove(0).expect_err("refused");
    println!("#9214 {verb}: {why}");
    why
}

/// What could make the walk end wrong waits: with a guest 30 m off on its way to a seat it takes only while nobody's
/// card is on top, a card played (it writes `top`) and the table cleared away are refused, each saying who is on its way
/// and for about how long; a deal, which touches neither, goes ahead. Once the guest sits, the card is played.
#[test]
fn i9214_an_act_that_would_spoil_the_walk_waits_and_says_for_how_long() {
    let t = table_at();
    let far = Vec3::new(t.x, 0, t.z - 30_000_000);
    let mut g = Game::from(vec![start_of(0), far]);
    g.sit(0, 200);
    let guest = g.sent(1, "test:sit_if_clear", 20);
    g.ok(0, "test:deal", 20);
    for verb in ["test:play_card", "test:clear_away"] {
        let why = refused(&mut g, 0, verb, 20);
        assert!(why.starts_with("thing-reserved: "), "{why}");
        assert!(
            why.contains(&replica::world_model::show(member(1))),
            "{why}"
        );
        assert!(why.contains(", on its way to it, about "), "{why}");
        assert!(why.contains("; next: "), "{why}");
        let left: i64 = why
            .split(", about ")
            .nth(1)
            .and_then(|w| w.split(' ').next())
            .and_then(|n| n.parse().ok())
            .expect("a number of seconds");
        assert!((10..=22).contains(&left), "30 m at 1.4 m/s: {why}");
    }
    let _ = g.all(Vec::new(), 600);
    assert_eq!(guest(), vec![Ok(())], "the guest got its seat");
    assert!(seated(&g.now(), member(1)));
    g.ok(0, "test:play_card", 60);
    g.world.stop();
}

/// What the walker's act needs is asked again as it gets there. Two walk to the table; the nearer puts itself on top as
/// it sits (its own seat's act, which nobody's walk holds back), and the other, which takes a seat only while nobody is
/// on top, is refused as its walk ends: the need's reason, that it changed on the way, and what to do next. It stands,
/// unlinked, and its next act goes ahead.
#[test]
fn i9214_a_need_that_no_longer_holds_on_arrival_ends_the_act_with_nothing_done() {
    let t = table_at();
    let far = Vec3::new(t.x, 0, t.z - 12_000_000);
    let mut g = Game::from(vec![start_of(1), far]);
    let guest = g.sent(1, "test:sit_if_clear", 2);
    g.ok(0, "test:sit_on_top", 500);
    let why = guest().remove(0).expect_err("refused on arrival");
    println!("#9214 on arrival: {why}");
    assert!(why.starts_with("already_linked: "), "{why}");
    assert!(
        why.contains("it changed while you were on your way") && why.contains("; next: "),
        "{why}"
    );
    let r = g.now();
    assert!(!seated(&r, member(1)), "it stands");
    assert_eq!(linked(&r, wheel(), ":player", 2), 0, "nothing half done");
    let near = |r: &Replica| r.tree().links_at(member(1)).len();
    assert_eq!(near(&r), 0, "it holds nothing");
    g.ok(1, "test:sit_in", 200);
    g.world.stop();
}

/// Two who come to listen in one tick are each given a chair of their own: a seat of another thing that a Soul is on its
/// way to is not free, as one of the thing's own is not.
#[test]
fn i9214_two_listeners_sent_in_one_tick_get_two_chairs() {
    let t = table_at();
    let starts = vec![
        Vec3::new(t.x, 0, t.z - 12_000_000),
        Vec3::new(t.x + 1_500_000, 0, t.z - 12_000_000),
    ];
    let mut g = Game::band(starts);
    let sent = (0..2)
        .map(|k| (k, "test:join_listener", Some(band()), BTreeMap::new()))
        .collect();
    let a = g.all_said(sent, 600);
    println!("#9214 two in one tick: {a:?}");
    assert!(a.iter().all(Result::is_ok), "none refused: {a:?}");
    let r = g.now();
    let chair = |k: usize| {
        let t = r.tree();
        let body = t.handle(member(k)).and_then(|h| t.node(h));
        let body = body.expect("the body");
        (body.parent(), body.slot())
    };
    assert!(seated(&r, member(0)) && seated(&r, member(1)), "both sit");
    assert_ne!(chair(0), chair(1), "each its own");
    assert_eq!(linked(&r, band(), ":listener", 2), 2, "both listen");
    g.world.stop();
}

/// The place `k`'s act lands at, in ticks after it is sent, in a world where nobody else acts: when `k` holds link `ty`.
fn lands(g: &Game, ty: &str, k: usize, sent: i64) -> i64 {
    g.when(|r| link_of(r, wheel(), ty, member(k)).is_some()) / 50_000 - sent
}

/// The table's `phase` (29) as last written.
fn phase(r: &Replica) -> Option<Value> {
    field(r, wheel(), PHASE)
}
const PHASE: u64 = 29;

/// An act that takes 15 s and needs nobody's card on top is let in while a Soul walks up, as it writes nothing that one
/// needs. That Soul sits and puts itself on top before the act is done, so the act ends with the need's reason, that it
/// changed, and what to do next, and writes nothing. Before, it wrote its effect on a need that no longer held.
#[test]
fn i9214_a_slow_act_writes_nothing_once_a_walker_has_changed_what_it_needs() {
    let t = table_at();
    let far = Vec3::new(t.x, 0, t.z - 12_000_000);
    let mut g = Game::from(vec![start_of(1), far]);
    let was = phase(&g.now());
    let walker = g.sent(1, "test:sit_on_top", 2);
    let slow = g.sent(0, "test:tidy_up", 500);
    assert_eq!(walker(), vec![Ok(())], "the walker sits");
    let r = g.now();
    assert_eq!(linked(&r, wheel(), ":top", 2), 1, "and is on top");
    let slow = slow();
    println!("#9214 the slow act: {slow:?}, phase {:?}", phase(&r));
    let why = slow[0].clone().expect_err("refused as it lands");
    assert!(why.starts_with("already_linked: "), "{why}");
    assert!(
        why.contains("it changed before you were done") && why.contains("; next: "),
        "{why}"
    );
    assert_eq!(phase(&r), was, "nothing written");
    // With nobody on top by its end, the same act is done.
    let mut g = Game::from(vec![start_of(1), far]);
    let slow = g.sent(0, "test:tidy_up", 500);
    assert_eq!(slow(), vec![Ok(())], "nothing changed");
    assert_ne!(phase(&g.now()), was, "written");
    g.world.stop();
}

/// Content's bed, which is no game and has no turns: one Soul walks 14 m to lie in it while another walks up to make it,
/// which takes an empty bed. The first is lying in it before the other's hand is on it, so the bed is not made over it.
#[test]
fn i9214_a_bed_is_not_made_over_one_who_lay_down_meanwhile() {
    let b = band_at();
    let at = |x: i64, z: i64| Vec3::new(b.x + x, 0, b.z + z);
    let mut g = Game::with_bed(vec![at(-2_500_000, -8_000_000), at(0, 12_000_000)]);
    let on = |k, verb| (k, verb, Some(band()), BTreeMap::new());
    let a = g.each_at(vec![(0, on(0, "test:lie")), (5, on(1, "test:make"))], 700);
    println!("#9214 the bed: {a:?}");
    let r = g.now();
    assert_eq!(a.len(), 2, "each answered once: {a:?}");
    assert!(a[0].1.is_ok(), "it lies down: {a:?}");
    assert_eq!(linked(&r, band(), ":sleeper", 2), 1, "one in the bed");
    assert_eq!(a[1].1, Err("already_linked".to_owned()), "{a:?}");
    assert!(g.events("test:bed_made").is_empty(), "not made");
    g.world.stop();
}

/// Two walk to two seats: one puts itself on top as it sits, the other takes a seat only while nobody is on top. The
/// second gets there first by its walk but is still lowering itself as the other is on top: its seat is given back and it
/// stands, holding nothing, and it can sit in by an act that needs no such thing.
#[test]
fn i9214_a_sit_whose_need_goes_as_it_lowers_itself_leaves_the_body_standing() {
    let starts = || vec![start_of(0), start_of(1)];
    let mut g = Game::from(starts());
    g.ok(0, "test:sit_if_clear", 200);
    let clear = lands(&g, ":player", 0, 0);
    g.world.stop();
    let mut g = Game::from(starts());
    g.ok(1, "test:sit_on_top", 200);
    let top = lands(&g, ":top", 1, 0);
    g.world.stop();
    // The sit's hand-over is 12 ticks after its walk ends; this one's would come 5 ticks after the other is on top.
    let gap = top + 5 - clear;
    let mut g = Game::from(starts());
    let (first, second) = match gap >= 0 {
        true => ((1, "test:sit_on_top"), (0, "test:sit_if_clear")),
        false => ((0, "test:sit_if_clear"), (1, "test:sit_on_top")),
    };
    let one = g.sent(first.0, first.1, gap.abs());
    let two = g.sent(second.0, second.1, 300);
    let (on_top, if_clear) = match gap >= 0 {
        true => (one(), two()),
        false => (two(), one()),
    };
    println!("#9214 lands at {clear} and {top}: {on_top:?}, {if_clear:?}");
    assert_eq!(on_top, vec![Ok(())], "one is on top");
    let why = if_clear[0].clone().expect_err("refused as it sits");
    assert!(why.starts_with("already_linked: "), "{why}");
    assert!(why.contains("it changed before you were done"), "{why}");
    let r = g.now();
    assert!(!seated(&r, member(0)), "it stands");
    assert_eq!(r.tree().links_at(member(0)).len(), 0, "holding nothing");
    g.ok(0, "test:sit_in", 200);
    assert!(seated(&g.now(), member(0)), "and sits by another act");
    g.world.stop();
}

/// A leave is taken whatever changed while it rose: one whose entry gives it a need of the table, which another's sit
/// takes away before its feet are on the floor, still lets its player go.
#[test]
fn i9214_a_leave_is_taken_though_what_it_needs_changed_while_it_rose() {
    let seated_one = || {
        let mut g = Game::from(vec![start_of(0), start_of(1)]);
        g.ok(0, "test:sit_in", 200);
        g
    };
    let mut g = seated_one();
    g.ok(1, "test:sit_on_top", 200);
    let top = lands(&g, ":top", 1, 200);
    g.world.stop();
    let mut g = seated_one();
    let on_top = g.sent(1, "test:sit_on_top", top - 5);
    let left = g.sent(0, "test:leave_if_clear", 200);
    println!("#9214 a leave, on top at {top}: {:?}", on_top());
    assert_eq!(left(), vec![Ok(())], "it leaves");
    let r = g.now();
    let on_top = g.when(|r| link_of(r, wheel(), ":top", member(1)).is_some());
    let gone = g.when(|r| link_of(r, wheel(), ":player", member(0)).is_none());
    assert!(on_top < gone, "on top at {on_top}, gone at {gone}");
    assert!(!seated(&r, member(0)), "it stands");
    assert_eq!(linked(&r, wheel(), ":player", 2), 0, "and holds no link");
    g.world.stop();
}

/// Where five start: 21 m off the table, 1.5 m apart.
fn five() -> Vec<Vec3> {
    let t = table_at();
    (0..5)
        .map(|k| Vec3::new(t.x - 3_000_000 + k * 1_500_000, 0, t.z - 21_000_000))
        .collect()
}

/// Whose turn it is, of five.
fn turn(r: &Replica) -> Option<usize> {
    (0..5).find(|k| link_of(r, wheel(), ":turn", member(*k)).is_some())
}

/// Every hand of the table stays with the one of the first `n` who drew it, and no body holds two.
fn own_hands(g: &Game, n: usize) {
    let after = g.after_each_part(|r| (0..n).map(|k| held_by(r, member(k))).collect::<Vec<_>>());
    let mut whose: BTreeMap<Id, usize> = BTreeMap::new();
    for hands in after {
        for (k, held) in hands.iter().enumerate() {
            assert!(held.len() <= 1, "{k} holds {held:?}");
            for h in held {
                assert_eq!(*whose.entry(*h).or_insert(k), k, "{h:?} changed hands");
            }
        }
    }
}

/// Four set off for the card table together and one turns back on its way. The other three sit, draw, deal and play while
/// a fifth walks up, which takes the seat left free. Nobody is refused, and each hand stays its drawer's.
#[test]
fn i9214_four_come_one_turns_back_and_the_rest_play_while_a_fifth_walks_up() {
    let mut g = Game::from(five());
    let at = |k, verb| (k, verb, Some(wheel()), BTreeMap::new());
    let mut come: Vec<_> = (0..4)
        .map(|k| (5 * k as i64, at(k, "test:sit_in")))
        .collect();
    let back = (3, "eden:walk", Some(ground()), point(five()[3]));
    come.push((120, back));
    let a = g.each_at(come, 1_200);
    println!("#9214 four come, one turns back: {a:?}");
    for (k, r) in &a {
        assert!(r.is_ok() || *k == 3, "{k} is refused: {a:?}");
    }
    let r = g.now();
    let sits: Vec<_> = (0..5).filter(|k| seated(&r, member(*k))).collect();
    assert_eq!(sits, vec![0, 1, 2], "three sit");
    assert_eq!(linked(&r, wheel(), ":player", 5), 3, "and play");
    // The fifth sets off, and all else is done while it walks.
    let mut a = g.each_at(vec![(0, at(4, "test:sit_in"))], 0);
    assert!(a.is_empty(), "on its way: {a:?}");
    for k in 0..3 {
        a.extend(g.each_at(vec![(0, at(k, "test:draw_a_hand"))], 10));
    }
    a.extend(g.each_at(vec![(0, at(1, "test:deal"))], 10));
    for _ in 0..3 {
        let k = turn(&g.now()).expect("somebody's turn");
        a.extend(g.each_at(vec![(0, at(k, "test:play_card"))], 40));
    }
    println!("#9214 while the fifth walks: {a:?}");
    assert_eq!(a.len(), 7, "each answered once: {a:?}");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "none refused: {a:?}");
    assert!(!seated(&g.now(), member(4)), "it still walks");
    let _ = g.all(Vec::new(), 1_000);
    assert!(seated(&g.now(), member(4)), "the fifth sits");
    let a = g.all(vec![at(4, "test:draw_a_hand")], 20);
    assert!(a[0].is_ok(), "and draws: {a:?}");
    own_hands(&g, 5);
    g.world.stop();
}

/// The world stops while four walk to the card table and starts again: no walk holds the table or a seat of it. All four
/// ask again, sit, draw, deal and play, none refused, and each hand stays its drawer's.
#[test]
fn i9214_four_walkers_over_a_restart_all_sit_and_play() {
    let mut g = Game::from(five()[..4].to_vec());
    let at = |k, verb| (k, verb, Some(wheel()), BTreeMap::new());
    let come = || {
        (0..4)
            .map(|k| (5 * k as i64, at(k, "test:sit_in")))
            .collect()
    };
    assert!(g.each_at(come(), 100).is_empty(), "all still walk");
    let mut g = g.reopen();
    assert_eq!(linked(&g.now(), wheel(), ":player", 4), 0, "nobody sits");
    let mut a = g.each_at(come(), 1_200);
    assert!(
        (0..4).all(|k| seated(&g.now(), member(k))),
        "all sit: {a:?}"
    );
    let draws = (0..4).map(|k| (0, at(k, "test:draw_a_hand"))).collect();
    a.extend(g.each_at(draws, 20));
    a.extend(g.each_at(vec![(0, at(2, "test:deal"))], 20));
    for _ in 0..3 {
        let k = turn(&g.now()).expect("somebody's turn");
        a.extend(g.each_at(vec![(0, at(k, "test:play_card"))], 60));
    }
    println!("#9214 after a restart: {a:?}");
    assert_eq!(a.len(), 12, "each answered once: {a:?}");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "none refused: {a:?}");
    own_hands(&g, 4);
    g.world.stop();
}

/// Content's band as written, but that a member 3 m off is not there yet (12 m): so one who sits at the card table, 6 m
/// off, stands up and walks to join it, as a drummer at drums across the town does.
const FAR_BAND: One = One {
    entry: include_str!("../../../../../content/kinds/music/band.json"),
    kind: "eden:band",
    swaps: &[("\"within_mm\": 12000", "\"within_mm\": 3000")],
    places: &[
        (1, [-150, 0, 750], [-150, 750]),
        (2, [-600, 0, -1_500], [-600, -1_500]),
        (3, [0, 0, -500], [0, -500]),
    ],
};

/// [`FAR_BAND`] with room for two seated players, and for one.
const ROOM_FOR_TWO: One = One {
    swaps: &[
        ("\"within_mm\": 12000", "\"within_mm\": 3000"),
        ("\"most\": 10,", "\"most\": 2,"),
    ],
    ..FAR_BAND
};
const ROOM_FOR_ONE: One = One {
    swaps: &[
        ("\"within_mm\": 12000", "\"within_mm\": 3000"),
        ("\"most\": 10,", "\"most\": 1,"),
    ],
    ..FAR_BAND
};

/// [`ROOM_FOR_TWO`], its seated players joining only while somebody leads.
const ROOM_FOR_TWO_LED: One = One {
    swaps: &[
        ("\"within_mm\": 12000", "\"within_mm\": 3000"),
        ("\"most\": 10,", "\"most\": 2,"),
        (
            r#""join_seated_player": {
      "who": "anyone",
      "starts": "act",
      "needs": [],"#,
            r#""join_seated_player": {
      "who": "anyone",
      "starts": "act",
      "needs": [{ "need": "linked", "link": "leader" }],"#,
        ),
    ],
    ..FAR_BAND
};

/// Pip (0) 40 m off, Wren (1) by the card table, which it sits down at, and two within the band's reach (2, 3).
fn far_and_near(one: One) -> Game {
    let (b, t) = (band_at(), table_at());
    let near = |x: i64| Vec3::new(b.x + x, 0, b.z + 1_500_000);
    let starts = vec![
        Vec3::new(t.x, 0, t.z - 40_000_000),
        start_of(1),
        near(0),
        near(1_000_000),
    ];
    let mut g = Game::with_one(one, starts);
    g.ok(1, "test:sit_in", 200);
    g
}

fn plays(r: &Replica, k: usize) -> bool {
    link_of(r, band(), ":seated_player", member(k)).is_some()
}

type Act = (usize, &'static str, Option<Id>, BTreeMap<u64, Value>);
const JOIN: &str = "test:join_seated_player";

fn asks(k: usize, verb: &'static str) -> Act {
    (k, verb, Some(band()), BTreeMap::new())
}

/// `k` is refused the band's last place while member `by` walks to it: by name, told who comes and for about how long.
fn no_room(g: &mut Game, k: usize, by: usize) {
    let why = g.all_said(vec![asks(k, JOIN)], 20).remove(0);
    let why = why.expect_err("no room for it");
    println!("#9214 the last place, {k}: {why}");
    assert!(why.starts_with("thing-reserved: "), "{why}");
    let walker = replica::world_model::show(member(by));
    let who = format!("is kept for {walker}, on its way to it, about ");
    assert!(why.contains(&who), "names {walker}: {why}");
    assert!(
        why.ends_with("; next: ask again only if it turns back, or choose something else"),
        "{why}"
    );
}

/// The band takes ten seated players. While Pip walks 40 m to be one, Wren, seated elsewhere, asks seven times and gets
/// in each time (its first makes it one, the rest keep it so), and nobody else is kept waiting while Wren itself walks.
#[test]
fn i9214_a_place_for_ten_lets_a_second_in_while_the_first_walks() {
    let mut g = far_and_near(FAR_BAND);
    let mut acts = vec![(0, asks(0, JOIN))];
    // (its first walk is over by the second)
    acts.push((20, asks(1, JOIN)));
    acts.extend((0..6).map(|n| (200 + 40 * n, asks(1, JOIN))));
    acts.push((25, asks(2, "test:join_leader")));
    acts.push((30, asks(3, JOIN)));
    let a = g.each_at(acts, 1_000);
    println!("#9214 a place for ten: {a:?}");
    assert_eq!(a.len(), 10, "each answered once: {a:?}");
    assert!(a.iter().all(|(_, r)| r.is_ok()), "none refused: {a:?}");
    let seen = g.after_each_part(|r| [0, 1, 3].map(|k| plays(r, k)));
    assert!(
        seen.contains(&[false, false, true]),
        "the third joins while both walk: {seen:?}"
    );
    assert!(
        seen.contains(&[false, true, true]),
        "Wren joins while Pip walks: {seen:?}"
    );
    let r = g.now();
    assert_eq!(linked(&r, band(), ":seated_player", 4), 3, "all three play");
    assert_eq!(linked(&r, band(), ":leader", 4), 1, "and one leads");
    g.world.stop();
}

/// Room for two, one there and Pip on its way to the last place: Wren, who would walk, and one near, who would not, are
/// both refused in time. One refused holds nothing. When Pip turns back the place is free at once, and Wren has it.
#[test]
fn i9214_the_last_place_is_the_walkers_until_it_gives_up() {
    let mut g = far_and_near(ROOM_FOR_TWO);
    let a = g.all(vec![asks(2, JOIN)], 20);
    assert!(a[0].is_ok(), "one is there: {a:?}");
    let a = g.each_at(vec![(0, asks(0, JOIN))], 20);
    assert!(a.is_empty(), "Pip walks: {a:?}");
    no_room(&mut g, 1, 0);
    no_room(&mut g, 3, 0);
    // One who is a member already takes no more room.
    let a = g.all_said(vec![asks(2, JOIN)], 20);
    assert!(a[0].is_ok(), "a member stays one: {a:?}");
    let t = table_at();
    let back = point(Vec3::new(t.x, 0, t.z - 40_000_000));
    let a = g.each_at(
        vec![
            (0, (0, "eden:walk", Some(ground()), back)),
            (5, asks(1, JOIN)),
        ],
        400,
    );
    println!("#9214 Pip turns back: {a:?}");
    assert!(
        a.iter().any(|(k, r)| *k == 1 && r.is_ok()),
        "Wren gets in: {a:?}"
    );
    let r = g.now();
    let who: Vec<_> = (0..4).filter(|k| plays(&r, *k)).collect();
    assert_eq!(who, vec![1, 2], "two play, as many as there is room for");
    g.world.stop();
}

/// Pip's walk to the last place ends refused: the leader its join needs leaves while it walks (a leave waits on nobody).
/// The place is reserved for nobody then: with a leader again, Wren has it.
#[test]
fn i9214_the_last_place_is_free_once_the_walkers_own_act_is_refused() {
    let mut g = far_and_near(ROOM_FOR_TWO_LED);
    let a = g.all(vec![asks(2, "test:join_leader")], 100);
    assert!(a[0].is_ok(), "one leads: {a:?}");
    let a = g.all(vec![asks(3, JOIN)], 20);
    assert!(a[0].is_ok(), "one is there: {a:?}");
    let pip = g.sent_to(0, JOIN, Some(band()), BTreeMap::new(), 20);
    no_room(&mut g, 1, 0);
    let a = g.all(vec![asks(2, "test:leave_leader")], 1_000);
    assert!(a[0].is_ok(), "the leader leaves: {a:?}");
    let why = pip().remove(0).expect_err("refused on arrival");
    println!("#9214 the walker to the last place: {why}");
    assert!(why.starts_with("not_linked: it changed "), "{why}");
    assert!(!plays(&g.now(), 0), "and is no player");
    let a = g.all(vec![asks(2, "test:join_leader")], 100);
    assert!(a[0].is_ok(), "a leader again: {a:?}");
    let a = g.all(vec![asks(1, JOIN)], 400);
    assert!(a[0].is_ok(), "the place is free: {a:?}");
    let r = g.now();
    let who: Vec<_> = (0..4).filter(|k| plays(&r, *k)).collect();
    assert_eq!(who, vec![1, 3], "two play");
    g.world.stop();
}

/// The world stops while Pip walks to the last place and starts again: its walk holds nothing, and Wren has the place.
#[test]
fn i9214_the_last_place_is_free_after_a_restart() {
    let mut g = far_and_near(ROOM_FOR_TWO);
    let a = g.all(vec![asks(2, JOIN)], 20);
    assert!(a[0].is_ok(), "one is there: {a:?}");
    assert!(g.each_at(vec![(0, asks(0, JOIN))], 20).is_empty());
    no_room(&mut g, 1, 0);
    let mut g = g.reopen();
    let a = g.all(vec![asks(1, JOIN)], 400);
    assert!(a[0].is_ok(), "after a restart: {a:?}");
    let r = g.now();
    assert!(plays(&r, 1) && plays(&r, 2) && !plays(&r, 0), "those two");
    g.world.stop();
}

/// A place with room for one is as it was: the second is refused while the first walks to it, and once it is there.
#[test]
fn i9214_a_place_for_one_refuses_a_second_while_the_first_walks() {
    let mut g = far_and_near(ROOM_FOR_ONE);
    assert!(g.each_at(vec![(0, asks(0, JOIN))], 20).is_empty());
    no_room(&mut g, 1, 0);
    let _ = g.all(Vec::new(), 1_000);
    assert!(plays(&g.now(), 0), "the first has it");
    let a = g.all(vec![asks(1, JOIN)], 400);
    println!("#9214 a place for one: {a:?}");
    assert!(a[0].is_err(), "no room: {a:?}");
    assert_eq!(linked(&g.now(), band(), ":seated_player", 4), 1);
    g.world.stop();
}
