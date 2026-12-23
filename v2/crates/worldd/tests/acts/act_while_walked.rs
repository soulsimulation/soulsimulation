//! #9214: an act at a thing while a Soul is still on its way to a place of it, on a served world (lockstep, 50 ms a
//! tick), with content's band and card table (`table_leave.rs`). A leader calls and counts in a tune while three
//! listeners walk to their seats and two players come in; a round of cards goes on while a guest walks up from 40 m. An
//! act that could make the walk end wrong waits, and says who walks and for about how long. A need of the thing that no
//! longer holds as the walker gets there ends its act with the reason, nothing of it done.
//! `cargo test -p worldd --test acts act_while_walked -- --nocapture`.
use super::table_leave::{Game, band, band_at, held_by, member, seated, start_of, table_at};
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
