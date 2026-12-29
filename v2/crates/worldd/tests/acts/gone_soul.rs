//! A Soul that leaves the world for good in the middle of an act leaves nothing taken behind it, on a served world
//! (lockstep, 50 ms a tick) with content's card table (`table_leave.rs`), each player the body of a Soul of its own. It
//! leaves while it sits down, while it stands up, while its hand plays a card, and while its act holds the whole table;
//! the next Soul then takes the very seat it had, and the acts at the table go on. So also when an act of its own waits
//! behind the one it leaves in, and over a restart. `cargo test -p worldd --test acts gone_soul -- --nocapture`.
use super::table_leave::{Game, member, seated, start_of};
use super::*;

/// The seat a player who comes from [`start_of`]`(0)` takes, by its slot.
const NORTH: u64 = 1;
const SOUTH: u64 = 3;

/// The argument that names a seat.
fn seat(slot: u64) -> BTreeMap<u64, Value> {
    let pair = vec![Value::Bytes(b"seat".to_vec()), Value::Uint(slot)];
    BTreeMap::from([(1, Value::Array(vec![Value::Array(pair)]))])
}

fn there(r: &Replica, k: usize) -> bool {
    r.tree().handle(member(k)).is_some()
}

/// The table with three players by it, none seated.
fn game() -> Game {
    Game::of_souls((0..3).map(start_of).collect())
}

/// Player 0's act `verb`, its Soul's leave `after` ticks later, and the world run `on` ticks from there.
fn leaves_during(g: &mut Game, verb: &str, after: i64, on: i64) {
    let a = g.each_at(
        vec![
            (0, (0, verb, Some(wheel()), BTreeMap::new())),
            (after, (0, answers::LEAVE, None, BTreeMap::new())),
        ],
        on,
    );
    println!("{verb}, gone {after} ticks on: {a:?}");
    assert!(
        a.iter().any(|(_, r)| r.is_ok()),
        "the leave is taken: {a:?}"
    );
    assert!(!there(&g.now(), 0), "it is gone");
}

/// How many runs the log has begun and not ended, and the links of runs (`sim::forms::uses`) that still stand at the
/// table.
fn left_open(g: &Game) -> (usize, usize) {
    let runs = |event: &str| -> BTreeSet<u64> {
        let all = g.events(event).into_iter();
        all.filter_map(|(_, f, _)| match f.get(&1) {
            Some(Value::Uint(run)) => Some(*run),
            _ => None,
        })
        .collect()
    };
    let (begun, ended) = (runs("souls:form-started"), runs("souls:form-ended"));
    let r = g.now();
    let t = r.tree();
    let held = t.links_at(wheel());
    let held = held.iter().filter(|l| sim::forms::uses(t.ty(l).as_str()));
    (begun.difference(&ended).count(), held.count())
}

/// Player 1 asks for seat `slot`: what it is told when it does not get it.
fn next_in(g: &mut Game, slot: u64) -> Option<String> {
    let a = g
        .all_said(vec![(1, "test:sit_in", Some(wheel()), seat(slot))], 300)
        .remove(0);
    match a {
        Ok(_) if seated(&g.now(), member(1)) => None,
        other => Some(format!("{other:?}")),
    }
}

/// Of each `after`, a world where player 0's Soul leaves that many ticks into `verb`: none may leave the seat taken or a
/// run open, for one who asks at once and for one who asks 3 s later.
fn frees_the_seat(ready: impl Fn() -> Game, verb: &str, after: &[i64]) {
    let mut wrong = Vec::new();
    for (after, on) in after.iter().flat_map(|a| [(*a, 2), (*a, 60)]) {
        let mut g = ready();
        leaves_during(&mut g, verb, after, on);
        let told = next_in(&mut g, NORTH);
        let open = left_open(&g);
        println!("{verb} {after}, asked {on} on: {told:?}; runs open, holds left: {open:?}");
        if told.is_some() || open != (0, 0) {
            wrong.push((after, on, told, open));
        }
        g.world.stop();
    }
    assert!(wrong.is_empty(), "{verb}: {wrong:?}");
}

/// The tick, after `verb` is sent, at which `what` came to be in a world where nobody leaves.
fn tick_of(ready: impl Fn() -> Game, verb: &str, what: impl Fn(&Replica) -> bool) -> i64 {
    let mut g = ready();
    let since = g.ticks();
    g.ok(0, verb, 300);
    let at = g.when(what) / 50_000 - since;
    g.world.stop();
    assert!(at > 0, "{verb} takes time: {at}");
    at
}

/// It walks up and sits down: gone as it walks, as it lowers itself, and as it settles in the seat it was given.
#[test]
fn a_soul_gone_as_it_sits_down_leaves_its_seat_free() {
    let at = tick_of(game, "test:sit_in", |r| seated(r, member(0)));
    println!("it is in the seat {at} ticks on");
    frees_the_seat(game, "test:sit_in", &[at - 25, at - 6, at + 3]);
}

/// One seated, the first of three.
fn one_sits() -> Game {
    let mut g = game();
    g.ok(0, "test:sit_in", 200);
    g
}

/// It stands up by the table's own leave: gone as it rises, and as it steps out.
#[test]
fn a_soul_gone_as_it_stands_up_leaves_its_seat_free() {
    let at = tick_of(one_sits, "test:leave", |r| !seated(r, member(0)));
    println!("it is out of the seat {at} ticks on");
    frees_the_seat(one_sits, "test:leave", &[2, at / 2, at - 1, at + 1]);
}

/// Its act holds the whole table from its walk on: gone as it lowers itself, the table is free for all.
#[test]
fn a_soul_gone_in_an_act_that_holds_the_whole_thing_frees_it() {
    let at = tick_of(game, "test:sit_and_count", |r| seated(r, member(0)));
    println!("it is in the seat {at} ticks on");
    frees_the_seat(game, "test:sit_and_count", &[at - 25, at - 6, at + 3]);
}

/// Two sit with their hands dealt, and it is player 0's turn.
fn a_round() -> Game {
    let mut g = game();
    for k in [0, 2] {
        g.ok(k, "test:sit_in", 200);
        g.ok(k, "test:draw_a_hand", 20);
    }
    g.ok(0, "test:deal", 20);
    g
}

/// Its hand is on its way with a card, which holds the whole table: gone before the card is down and just after it. The
/// turn is the other player's, who plays on.
#[test]
fn a_soul_gone_as_its_hand_moves_frees_the_table() {
    let at = tick_of(a_round, "test:play_card", top);
    println!("the card is down {at} ticks on");
    frees_the_seat(a_round, "test:play_card", &[2, at - 1, at + 1]);
    let mut g = a_round();
    leaves_during(&mut g, "test:play_card", at + 1, 60);
    let a = g.all_said(
        vec![(2, "test:play_card", Some(wheel()), BTreeMap::new())],
        80,
    );
    println!("the other player: {a:?}");
    assert!(a[0].is_ok(), "the round goes on: {a:?}");
    g.world.stop();
}

/// A move that repeats for a minute, as a dance does until its Soul's next act: gone in the middle of it, the table is
/// free at once and not at the minute's end.
#[test]
fn a_soul_gone_in_a_move_that_repeats_frees_the_table() {
    frees_the_seat(game, "test:keep_shuffling", &[2, 70]);
}

/// Whether anybody's card is on top.
fn top(r: &Replica) -> bool {
    let t = r.tree();
    let links = t.links_at(wheel());
    links.iter().any(|l| t.ty(l).as_str().ends_with(":top"))
}

/// How many hold the table's tally, and its count.
fn tally(r: &Replica) -> (usize, Option<Value>) {
    let t = r.tree();
    let held = t.links_at(wheel()).iter();
    let held = held
        .filter(|l| t.ty(l).as_str().ends_with(":tallier"))
        .count();
    let n = t.node(t.handle(wheel()).unwrap()).unwrap();
    (held, n.fields().get(&30).cloned())
}

/// A world saved with such a link of a Soul that had left it already: soon after its start the table is free and its
/// count cleared, and the next Soul takes it up.
#[test]
fn a_link_left_by_a_soul_long_gone_is_ended_at_the_start() {
    let mut g = Game::with_a_link_left((0..3).map(start_of).collect());
    g.each_at(vec![], 5);
    assert_eq!(tally(&g.now()), (0, Some(Value::Uint(0))));
    g.ok(1, "test:keep_tally", 5);
    assert_eq!(tally(&g.now()), (1, Some(Value::Uint(2))));
    g.world.stop();
}

/// A link its Soul keeps only while about the table goes with it, and the table is left as that link's own leave leaves
/// it (the count cleared): the next Soul takes it up. Before, a Soul's link stayed with a Soul that had gone.
#[test]
fn a_soul_gone_with_a_link_held_about_a_thing_leaves_it_free_as_its_own_leave_would() {
    let mut g = game();
    g.ok(0, "test:keep_tally", 5);
    assert_eq!(tally(&g.now()), (1, Some(Value::Uint(2))));
    let a = g.each_at(vec![(0, (0, answers::LEAVE, None, BTreeMap::new()))], 2);
    assert!(!there(&g.now(), 0), "it is gone: {a:?}");
    assert_eq!(tally(&g.now()), (0, Some(Value::Uint(0))));
    g.ok(1, "test:keep_tally", 5);
    assert_eq!(tally(&g.now()), (1, Some(Value::Uint(2))));
    g.world.stop();
}

/// It leaves the table and asks for a seat again while it still rises, so that act waits. Gone then, neither is left:
/// both seats are free, and the act that waited never begins.
#[test]
fn a_soul_gone_with_an_act_waiting_leaves_neither() {
    let mut wrong = Vec::new();
    for (slot, on) in [(NORTH, 2), (NORTH, 60), (SOUTH, 2), (SOUTH, 60)] {
        let mut g = one_sits();
        let a = g.each_at(
            vec![
                (0, (0, "test:leave", Some(wheel()), BTreeMap::new())),
                (2, (0, "test:sit_on_top", Some(wheel()), seat(SOUTH))),
                (5, (0, answers::LEAVE, None, BTreeMap::new())),
            ],
            on,
        );
        assert!(!there(&g.now(), 0), "it is gone");
        let (told, open) = (next_in(&mut g, slot), left_open(&g));
        println!("one waiting, seat {slot} asked {on} on: {told:?}, {open:?}; {a:?}");
        if told.is_some() || open != (0, 0) || top(&g.now()) {
            wrong.push((slot, on, told, open));
        }
        g.world.stop();
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// It stops its act as it walks up and leaves the world in the same tick: the act it stopped has its end too, and the
/// seat it was given is free.
#[test]
fn a_soul_gone_in_the_tick_it_stops_its_act_leaves_nothing_open() {
    let at = tick_of(game, "test:sit_in", |r| seated(r, member(0))) - 25;
    let mut g = game();
    let a = g.each_at(
        vec![
            (0, (0, "test:sit_in", Some(wheel()), BTreeMap::new())),
            (at, (0, "souls:cancel", None, BTreeMap::new())),
            (at, (0, answers::LEAVE, None, BTreeMap::new())),
        ],
        2,
    );
    assert!(!there(&g.now(), 0), "it is gone");
    let (told, open) = (next_in(&mut g, NORTH), left_open(&g));
    println!("stopped and gone {at} ticks on: {a:?}; {told:?}, {open:?}");
    assert_eq!((told, open), (None, (0, 0)), "{a:?}");
    g.world.stop();
}

/// The world stops after such a leave and starts on its own log, twice: the seat is free, and the second start finds
/// nothing more to end. A log written while such a run was still kept is let go in the same way.
#[test]
fn a_restart_lets_go_of_what_a_gone_soul_had() {
    let at = tick_of(game, "test:sit_in", |r| seated(r, member(0)));
    let mut g = game();
    leaves_during(&mut g, "test:sit_in", at - 6, 60);
    let mut g = g.reopen();
    assert_eq!(next_in(&mut g, NORTH), None, "the seat is free");
    assert_eq!(left_open(&g), (0, 0), "nothing is left open");
    let ended = g.events("souls:form-ended").len();
    let g = g.reopen();
    assert_eq!(
        g.events("souls:form-ended").len(),
        ended,
        "none ended again"
    );
    g.world.stop();
}
