//! #8139: content's band (`table_leave.rs`) on a served world (lockstep, 50 ms a tick): its two standing players are
//! each given a place of their own; one that walks off its place, and one at an instrument, are players still.
//! `cargo test -p worldd --test acts band_places -- --nocapture`.
use super::act_while_walked::{args, linked};
use super::table_leave::{Game, Sent, band, band_at, member, seated, table_at};
use super::*;

/// The band's place `body` stands in, by its slot's number.
fn place_of(r: &Replica, body: Id) -> Option<u64> {
    let t = r.tree();
    let n = t.handle(body).and_then(|h| t.node(h)).expect("the body");
    (n.parent() == Some(band())).then(|| n.slot()).flatten()
}

fn on(k: usize, verb: &'static str) -> (usize, &'static str, Option<Id>, BTreeMap<u64, Value>) {
    (k, verb, Some(band()), BTreeMap::new())
}

/// Two walk up from the same side and join as players in one tick: each has a place of its own, and a third is refused.
#[test]
fn i8139_two_players_from_one_door_stand_at_two_places() {
    let b = band_at();
    let from = |x: i64| Vec3::new(b.x + x, 0, b.z + 6_000_000);
    let mut g = Game::band(vec![from(0), from(1_000_000), from(2_000_000)]);
    let a = g.all(
        vec![on(0, "test:join_player"), on(1, "test:join_player")],
        400,
    );
    assert!(a.iter().all(Result::is_ok), "both join: {a:?}");
    let r = g.now();
    let mut places = [place_of(&r, member(0)), place_of(&r, member(1))];
    places.sort();
    println!("#8139 two players: {places:?}");
    assert_eq!(places, [Some(1), Some(2)], "each in a place of its own");
    let a = g.all(vec![on(2, "test:join_player")], 400);
    println!("#8139 a third: {a:?}");
    assert!(a[0].is_err(), "no third place to stand");
    assert_eq!(linked(&g.now(), band(), ":player", 3), 2);
    g.world.stop();
}

/// One joins as a player and stands at its place, then steps off it between tunes and walks 3 m; one joins as a
/// seated player from where it stands, not moved, then sits at another thing near (the card table's seat, 6 m off, for
/// a piano's). Both are players in the first tune and in the next. Each leaves the band, the seated one keeping its seat.
#[test]
fn i8139_a_player_off_its_place_and_one_at_an_instrument_play_the_next_tune() {
    let (b, t) = (band_at(), table_at());
    let by_table = Vec3::new(t.x + 2_500_000, 0, t.z);
    let mut g = Game::band(vec![
        Vec3::new(b.x, 0, b.z - 3_000_000),
        Vec3::new(b.x + 1_000_000, 0, b.z + 4_000_000),
        by_table,
    ]);
    let ok = |g: &mut Game, sent: Sent, ticks| {
        let what = sent.1;
        let a = g.all(vec![sent], ticks);
        assert!(a[0].is_ok(), "{what}: {a:?}");
    };
    ok(&mut g, on(0, "test:join_leader"), 200);
    ok(&mut g, on(1, "test:join_player"), 300);
    assert!(place_of(&g.now(), member(1)).is_some(), "at its place");
    ok(&mut g, on(2, "test:join_seated_player"), 100);
    assert_eq!(at(&g.now(), member(2)), by_table, "joined where it stood");
    let tune = |g: &mut Game, name: &str| {
        let call = (0, "test:call_tune", Some(band()), args(&[("tune", name)]));
        ok(g, call, 20);
        ok(g, on(0, "test:count_in"), 40);
        let r = g.now();
        assert_eq!(linked(&r, band(), ":player", 3), 1, "{name}: a player");
        assert_eq!(
            linked(&r, band(), ":seated_player", 3),
            1,
            "{name}: a seated player"
        );
    };
    tune(&mut g, "waltz");
    ok(&mut g, on(0, "test:end_tune"), 20);
    let off = Vec3::new(b.x - 3_000_000, 0, b.z + 1_000_000);
    ok(&mut g, (1, "eden:rise", None, BTreeMap::new()), 100);
    ok(&mut g, (1, "eden:walk", Some(ground()), point(off)), 200);
    assert_eq!(place_of(&g.now(), member(1)), None, "off its place");
    g.ok(2, "test:sit_in", 200);
    assert!(seated(&g.now(), member(2)), "seated at the other thing");
    tune(&mut g, "low_tide");
    ok(&mut g, on(1, "test:leave_player"), 40);
    ok(&mut g, on(2, "test:leave_seated_player"), 40);
    let r = g.now();
    assert_eq!(linked(&r, band(), "player", 3), 0, "neither plays on");
    assert!(seated(&r, member(2)), "it keeps its seat");
    g.world.stop();
}

/// #12088: a player in its place, spoken to by name from behind, stays turned as the place has it, and so does one who
/// sits and listens; once the player has left the band and its place, a word turns it.
#[test]
fn i12088_a_word_turns_no_player_in_its_place_and_no_listener_in_a_seat() {
    let b = band_at();
    let from = |x: i64, z: i64| Vec3::new(b.x + x, 0, b.z + z);
    let mut g = Game::band(vec![
        from(0, 3_000_000),
        from(4_000_000, 0),
        from(-3_000_000, 0),
    ]);
    let way = |g: &Game, k: usize| {
        let r = g.now();
        let t = r.tree();
        let n = t.handle(member(k)).and_then(|h| t.node(h)).expect("a body");
        n.place().expect("a place").orientation
    };
    // The speaker walks close by `k`, and says a word to it.
    let says = |g: &mut Game, to: usize| {
        let p = at(&g.now(), member(to));
        for (x, z) in [(900_000, 900_000), (-900_000, -900_000)] {
            let near = point(Vec3::new(p.x + x, 0, p.z + z));
            let a = g.all(vec![(2, "eden:walk", Some(ground()), near)], 1_000);
            println!("#12088 the speaker walks: {a:?}");
            let word = Value::Map(BTreeMap::from([(23, Value::Bytes(b"hello".to_vec()))]));
            let named = BTreeMap::from([(1, word), (worldd::words::TO, member(to).to_value())]);
            let a = g.all(vec![(2, "test:say", None, named)], 20);
            assert!(a[0].is_ok(), "said: {a:?}");
        }
    };
    let a = g.all(vec![on(0, "test:join_player")], 1_000);
    assert!(a[0].is_ok(), "a player: {a:?}");
    let a = g.all(vec![on(1, "test:join_listener")], 1_000);
    assert!(a[0].is_ok(), "a listener: {a:?}");
    assert!(place_of(&g.now(), member(0)).is_some(), "in its place");
    assert!(seated(&g.now(), member(1)), "in a seat");
    for k in [0, 1] {
        let before = way(&g, k);
        says(&mut g, k);
        assert_eq!(way(&g, k), before, "{k} stays as it was turned");
    }
    let a = g.all(vec![on(0, "test:leave_player")], 1_000);
    assert!(a[0].is_ok(), "it leaves: {a:?}");
    let a = g.all(vec![(0, "eden:rise", None, BTreeMap::new())], 200);
    assert!(a[0].is_ok(), "it steps out of its place: {a:?}");
    let before = way(&g, 0);
    says(&mut g, 0);
    assert_ne!(way(&g, 0), before, "free, it turns");
    g.world.stop();
}
