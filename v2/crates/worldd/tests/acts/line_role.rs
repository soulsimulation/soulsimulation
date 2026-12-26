//! #9143: a line for a role. A Soul that finds a role full waits in line for it (`souls:queue`, naming the role's
//! link and how many it takes); the world offers the role to the head when it has room, and the head's own act takes
//! it. On the card table's served world (`table_leave.rs`: content's table, read as written, four seats) and at
//! content's question stand (`content/kinds/conference/conference_question.json`, read as written, one asker), which
//! is not a seat and whose act carries the asker's own words.
//!
//! - The line is in order of arrival and public: each body is told its place (`souls:order-place`) for everyone.
//! - A place that frees is offered to the head (`souls:order-take`, with the act and the time it stands until) and
//!   refused to anyone else (`place-line-waits`), in the line or not, until the head has it.
//! - A head that does not take it within 20 s is ended `souls:order-offer-lapsed` and the next is offered.
//! - One that walks off is out of the line at once, and those behind it move up; so is one whose client has been away
//!   too long.
//!
//! `cargo test -p worldd --test acts line_role -- --nocapture`.
use super::table_leave::{Game, member, question_stand, seated, stand_at, table_at};
use super::*;
use replica::views::Level;

const PLAYER: (&str, u64) = ("test:player", 4);
const ASKER: (&str, u64) = ("test:asker", 1);
/// The stand's `words`.
const WORDS: u64 = 28;

/// Seven by the table: the first four 2.5 m off its sides (they sit in), the rest off its corners.
fn by_the_table() -> Vec<Vec3> {
    let t = table_at();
    [
        (0, -2_500_000),
        (2_500_000, 0),
        (0, 2_500_000),
        (-2_500_000, 0),
        (2_500_000, -2_500_000),
        (3_300_000, -3_300_000),
        (-2_500_000, 2_500_000),
    ]
    .into_iter()
    .map(|(dx, dz)| Vec3::new(t.x + dx, 0, t.z + dz))
    .collect()
}

/// Four in front of the question stand, 2.5 m to 3.5 m off it.
fn by_the_stand() -> Vec<Vec3> {
    let s = stand_at();
    [
        (-1_500_000, 2_500_000),
        (0, 3_500_000),
        (1_500_000, 2_500_000),
        (2_500_000, 500_000),
    ]
    .into_iter()
    .map(|(dx, dz)| Vec3::new(s.x + dx, 0, s.z + dz))
    .collect()
}

/// Who holds a link of `thing` whose type ends `ty`, among the first `n` members.
fn holding(g: &Game, thing: Id, ty: &str, n: usize) -> Vec<usize> {
    let r = g.now();
    (0..n)
        .filter(|k| link_of(&r, thing, ty, member(*k)).is_some())
        .collect()
}

/// The places member `k` was told, in order (`souls:order-place`, field 2).
fn places(g: &Game, k: usize) -> Vec<u64> {
    g.events(sim::orders::PLACE)
        .into_iter()
        .filter(|(node, ..)| *node == member(k))
        .filter_map(|(_, f, _)| match f.get(&2) {
            Some(Value::Uint(n)) => Some(*n),
            _ => None,
        })
        .collect()
}

/// The offers member `k` was made (`souls:order-take`): each one's act and the world time it stands until.
fn offers(g: &Game, k: usize) -> Vec<(String, u64)> {
    g.events(sim::orders::TAKE)
        .into_iter()
        .filter(|(node, ..)| *node == member(k))
        .filter_map(|(_, f, _)| match (f.get(&3), f.get(&5)) {
            (Some(Value::Text(act)), Some(Value::Uint(until))) => {
                Some((act.as_str().to_owned(), *until))
            }
            _ => None,
        })
        .collect()
}

/// How member `k`'s orders ended, in order.
fn ends(g: &Game, k: usize) -> Vec<String> {
    g.events("souls:order-ended")
        .into_iter()
        .filter(|(node, ..)| *node == member(k))
        .filter_map(|(_, f, _)| match f.get(&2) {
            Some(Value::Text(t)) => Some(t.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// Member `k` sends `verb` at `thing` with `args`, the world run `ticks` on: done, or its refusal's name and words.
fn act(
    g: &mut Game,
    k: usize,
    verb: &str,
    thing: Id,
    args: BTreeMap<u64, Value>,
    ticks: i64,
) -> Result<(), String> {
    g.all_said(vec![(k, verb, Some(thing), args)], ticks)
        .remove(0)
        .map(|_| ())
}

fn sit_in(g: &mut Game, k: usize, ticks: i64) -> Result<(), String> {
    act(g, k, "test:sit_in", wheel(), BTreeMap::new(), ticks)
}

/// Player `k` leaves the table and walks back to where it started, off the seats' stand points (60 ticks in all): one
/// who has left and stays standing by its chair is in the next one's way, which the world's make-way tells it.
fn leaves(g: &mut Game, k: usize) {
    g.ok(k, "test:leave", 40);
    let back = by_the_table()[k];
    let walked = g.each_at(vec![(0, (k, "eden:walk", Some(ground()), point(back)))], 20);
    assert!(
        walked.iter().all(|(_, r)| r.is_ok()),
        "walked off: {walked:?}"
    );
}

/// The head `k` sends its `sit_in`: seated within `ticks`, or what the world wrote about its way.
fn head_sits(g: &mut Game, k: usize, ticks: i64) {
    let sent = g.each_at(
        vec![(0, (k, "test:sit_in", Some(wheel()), BTreeMap::new()))],
        ticks,
    );
    if !seated(&g.now(), member(k)) {
        let waits = g.events("souls:place-way-waits");
        let told = g.events("souls:make-way");
        panic!(
            "{k} is not seated {ticks} ticks after its sit_in: answers {sent:?}; way waits {waits:?}; make-way {told:?}; \
             its order ended {:?}",
            ends(g, k)
        );
    }
    assert!(sent.iter().all(|(_, r)| r.is_ok()), "{k} sits in: {sent:?}");
}

/// The four sit in, and members `waiting` each wait in line for a player's place, in that order.
fn full_table(waiting: &[usize]) -> Game {
    let mut g = Game::from(by_the_table());
    for k in 0..4 {
        g.sit(k, 200);
    }
    assert_eq!(holding(&g, wheel(), ":player", 7), [0, 1, 2, 3], "full");
    for k in waiting {
        let q = g.queue_for(*k, wheel(), "test:sit_in", Some(PLAYER), 300, 120);
        assert!(matches!(q.as_slice(), [Ok(_)]), "{k} waits in line: {q:?}");
    }
    g
}

/// The issue's first check. A card table with four players; two more wait in line; one player leaves: the first in
/// line is offered the place and seated within 10 s, the second stays and is told its place; anyone else's `sit_in`
/// is refused while they wait. A later leave seats the second, and with no line left the table is anyone's again.
#[test]
fn i9143_a_place_that_frees_at_a_full_table_goes_to_the_first_in_line_then_the_second() {
    let mut g = full_table(&[4, 5]);
    println!(
        "#9143 table: places told: 4 {:?}, 5 {:?}",
        places(&g, 4),
        places(&g, 5)
    );
    assert_eq!(places(&g, 4), [1], "the first is told it is the head");
    assert_eq!(places(&g, 5), [2], "the second its place");
    assert!(
        offers(&g, 4).is_empty(),
        "nothing is offered while the table is full"
    );

    // A player leaves. Ten seconds are 200 ticks: the leave and its walk off 60, the two refusals 5 each, the head's
    // sit 120.
    leaves(&mut g, 0);
    let offered = offers(&g, 4);
    println!("#9143 table: the head is offered {offered:?}");
    assert_eq!(offered.len(), 1, "the head is offered the place once");
    assert_eq!(offered[0].0, "test:sit_in", "by the act it waits to send");
    assert!(offers(&g, 5).is_empty(), "and nobody behind it");
    let outsider = sit_in(&mut g, 6, 5).expect_err("one who did not wait");
    let second = sit_in(&mut g, 5, 5).expect_err("one who waits behind the head");
    println!("#9143 table: refused: an outsider {outsider}; the second {second}");
    for no in [&outsider, &second] {
        assert!(no.starts_with("place-line-waits"), "{no}");
        assert!(no.contains("souls:queue"), "it names the way on: {no}");
    }
    head_sits(&mut g, 4, 120);
    assert!(seated(&g.now(), member(4)), "seated within 10 s");
    assert_eq!(holding(&g, wheel(), ":player", 7), [1, 2, 3, 4]);
    assert_eq!(ends(&g, 4), [sim::orders::DONE], "its order is done");
    assert_eq!(places(&g, 5), [2, 1], "the second is told it is now first");
    assert!(ends(&g, 5).is_empty(), "and still waits");
    assert!(offers(&g, 5).is_empty(), "the table is full again");

    // Another leaves: the second is seated.
    leaves(&mut g, 1);
    assert_eq!(offers(&g, 5).len(), 1, "offered once");
    head_sits(&mut g, 5, 120);
    assert_eq!(holding(&g, wheel(), ":player", 7), [2, 3, 4, 5]);
    assert_eq!(ends(&g, 5), [sim::orders::DONE]);

    // What each of the two who waited is sent, read from the view tier and not from the log: its own order's record,
    // its places, its offer and its end, and nothing of the other's order, though the two stood 1.1 m apart.
    let views = g.views(&[member(4), member(5)], Level::Full);
    for (k, other, told) in [(4, 5, vec![1]), (5, 4, vec![2, 1])] {
        let (view, near) = &views[k - 4];
        let own = |name: &str| -> Vec<&BTreeMap<u64, Value>> {
            view.iter()
                .filter(|(node, n, _)| *node == member(k) && n == name)
                .map(|(_, _, f)| f)
                .collect()
        };
        let places: Vec<u64> = own(sim::orders::PLACE)
            .iter()
            .filter_map(|f| match f.get(&2) {
                Some(Value::Uint(n)) => Some(*n),
                _ => None,
            })
            .collect();
        println!(
            "#9143 view of {k}: places {places:?}, offers {}, orders {}, ends {}",
            own(sim::orders::TAKE).len(),
            own("souls:order").len(),
            own("souls:order-ended").len()
        );
        assert_eq!(places, told, "{k} is sent its places");
        assert_eq!(own(sim::orders::TAKE).len(), 1, "{k} is sent its offer");
        assert_eq!(own("souls:order").len(), 1, "{k}: its order's record");
        assert_eq!(own("souls:order-ended").len(), 1, "{k}: its end");
        let others: Vec<&String> = view
            .iter()
            .filter(|(node, n, _)| *node == member(other) && n.starts_with("souls:order"))
            .map(|(_, n, _)| n)
            .collect();
        assert!(
            others.is_empty(),
            "{k} is sent nothing of {other}'s order: {others:?}"
        );
        assert!(
            near.contains(&member(other)),
            "{other} was in the interest set of {k}: near enough to be sent what is for all near it"
        );
    }

    // Nobody waits: a place that frees is anyone's.
    leaves(&mut g, 2);
    sit_in(&mut g, 6, 200).expect("no line, no refusal");
    assert_eq!(holding(&g, wheel(), ":player", 7), [3, 4, 5, 6]);
    g.world.stop();
}

/// #9271: in a crowd a view is lowered to `outline` or `counts`, which send no entry. One who waits is sent what its
/// own order tells it all the same: its record, its place, its offer (read here before it answers: it takes the place
/// on what its view told it) and its end; and nothing of the order of the one behind it.
#[test]
fn i9271_one_who_waits_in_a_crowd_hears_its_offer_and_takes_the_place() {
    let mut g = full_table(&[4, 5]);
    let told = |g: &Game, level: Level, k: usize| -> Vec<(String, BTreeMap<u64, Value>)> {
        let (seen, _) = g.views(&[member(k)], level).remove(0);
        let (own, others): (Vec<_>, Vec<_>) = seen
            .into_iter()
            .filter(|(_, n, _)| n.starts_with("souls:order"))
            .partition(|(node, _, _)| *node == member(k));
        assert!(
            others.is_empty(),
            "{k} at {level:?} is sent another's: {others:?}"
        );
        own.into_iter().map(|(_, n, f)| (n, f)).collect()
    };
    let names = |of: &[(String, BTreeMap<u64, Value>)]| -> Vec<String> {
        of.iter().map(|(n, _)| n.clone()).collect()
    };
    leaves(&mut g, 0);
    let (order, place, take, end) = (
        "souls:order",
        sim::orders::PLACE,
        sim::orders::TAKE,
        "souls:order-ended",
    );
    for level in [Level::Outline, Level::Counts] {
        let head = told(&g, level, 4);
        println!("#9271 the head's view at {level:?}: {head:?}");
        assert_eq!(names(&head), [order, place, take], "{level:?}");
        let (_, offer) = &head[2];
        assert_eq!(offer.get(&2), Some(&wheel().to_value()), "the thing");
        assert!(offer.contains_key(&5), "and until when");
        assert_eq!(names(&told(&g, level, 5)), [order, place], "{level:?}");
    }
    head_sits(&mut g, 4, 120);
    assert_eq!(holding(&g, wheel(), ":player", 7), [1, 2, 3, 4]);
    // Its order's end too; the one behind it is told its new place. The same at every level: nothing twice.
    for level in [Level::Full, Level::Sampled, Level::Outline, Level::Counts] {
        assert_eq!(
            names(&told(&g, level, 4)),
            [order, place, take, end],
            "{level:?}"
        );
        assert_eq!(
            names(&told(&g, level, 5)),
            [order, place, place],
            "{level:?}"
        );
    }
    g.world.stop();
}

/// A head that does not answer costs the line 20 s and no more, and its order's end says why; one that walks off is
/// out at once and those behind move up.
#[test]
fn i9143_a_head_that_does_not_take_its_place_lapses_and_one_that_walks_off_closes_the_gap() {
    let mut g = full_table(&[4, 5, 6]);
    assert_eq!(
        (places(&g, 4), places(&g, 5), places(&g, 6)),
        (vec![1], vec![2], vec![3])
    );
    // The second walks off: the third moves up at once.
    let away = Vec3::new(table_at().x + 9_000_000, 0, table_at().z - 9_000_000);
    let walked = g.each_at(vec![(0, (5, "eden:walk", Some(ground()), point(away)))], 40);
    println!(
        "#9143 walk-off: {walked:?}; 5 ended {:?}; 6 told {:?}",
        ends(&g, 5),
        places(&g, 6)
    );
    assert_eq!(ends(&g, 5), [sim::orders::DISPLACED], "left its line");
    assert_eq!(places(&g, 6), [3, 2], "the one behind it moved up");

    // A place frees and the head sends nothing.
    leaves(&mut g, 0);
    let first = offers(&g, 4);
    assert_eq!(first.len(), 1, "the head is offered: {first:?}");
    assert!(offers(&g, 6).is_empty());
    // 20 s are 400 ticks; the offer was made within the 60 just run.
    g.all(Vec::new(), 400);
    println!(
        "#9143 lapse: 4 ended {:?}; 6 offered {:?}, told {:?}",
        ends(&g, 4),
        offers(&g, 6),
        places(&g, 6)
    );
    assert_eq!(
        ends(&g, 4),
        [sim::orders::LAPSED],
        "told why it lost its turn"
    );
    let next = offers(&g, 6);
    assert_eq!(next.len(), 1, "the next is offered");
    assert!(
        next[0].1 >= first[0].1 && next[0].1 <= first[0].1 + 20_100_000,
        "within a tick of the first offer's end: {first:?} then {next:?}"
    );
    assert_eq!(places(&g, 6), [3, 2, 1]);
    // The one that lapsed did not wait any more: its act is refused while another waits.
    let late = sit_in(&mut g, 4, 5).expect_err("it lost its turn");
    assert!(late.starts_with("place-line-waits"), "{late}");
    head_sits(&mut g, 6, 120);
    assert_eq!(holding(&g, wheel(), ":player", 7), [1, 2, 3, 6]);
    g.world.stop();
}

/// An order to wait for a role is checked against the thing's entry, and a line is for one role.
#[test]
fn i9143_an_order_for_a_role_names_a_link_of_the_thing_and_how_many_it_takes() {
    let mut g = full_table(&[]);
    let no_role = g.queue(4, wheel(), "test:sit_in", 300, 5);
    let no_link = g.queue_for(4, wheel(), "test:sit_in", Some(("test:dealer", 4)), 300, 5);
    let wrong = g.queue_for(4, wheel(), "test:sit_in", Some(("test:player", 9)), 300, 5);
    println!("#9143 intake: {no_role:?} {no_link:?} {wrong:?}");
    assert_eq!(no_role, [Err("order-queue-act".to_owned())]);
    assert_eq!(no_link, [Err("order-queue-role".to_owned())]);
    assert_eq!(wrong, [Err("order-queue-role".to_owned())]);
    // A seat's own line (the act the world commits) is as it was, and a thing has one line.
    let role = g.queue_for(4, wheel(), "test:sit_in", Some(PLAYER), 300, 60);
    assert!(matches!(role.as_slice(), [Ok(_)]), "{role:?}");
    let seat = g.queue(5, wheel(), "eden:sit", 300, 5);
    assert_eq!(seat, [Err("order-line-role".to_owned())]);
    g.world.stop();
}

pub(super) fn words(n: u64) -> Value {
    Value::Map(BTreeMap::from([(
        replica::audience::REFERENCE,
        id(9_000 + n).to_value(),
    )]))
}

fn post(g: &mut Game, k: usize, n: u64, ticks: i64) -> Result<(), String> {
    let pair = Value::Array(vec![Value::Bytes(b"words".to_vec()), words(n)]);
    let args = BTreeMap::from([(1, Value::Array(vec![pair]))]);
    act(g, k, "test:post_question", question_stand(), args, ticks)
}

fn takes_down(g: &mut Game, k: usize) {
    act(
        g,
        k,
        "test:withdraw_question",
        question_stand(),
        BTreeMap::new(),
        40,
    )
    .expect("it takes its question down");
}

/// The words on the stand.
fn shown(g: &Game) -> Option<Value> {
    let r = g.now();
    let t = r.tree();
    t.node(t.handle(question_stand()).unwrap())
        .unwrap()
        .fields()
        .get(&WORDS)
        .cloned()
}

/// The issue's second check, on a thing that is not a seat: a question is up at the stand; three Souls wait in line
/// to ask; each posts its own question in turn, once the one before has taken its question down; nobody posts out of
/// turn, and when the line is gone the stand is anyone's again.
#[test]
fn i9143_three_wait_in_line_at_the_question_stand_and_each_asks_in_turn() {
    let mut g = Game::with_stand(by_the_stand());
    // The world's places are read in its first ticks.
    g.all(Vec::new(), 20);
    post(&mut g, 3, 9, 60).expect("a question is up");
    for k in 0..3 {
        let q = g.queue_for(
            k,
            question_stand(),
            "test:post_question",
            Some(ASKER),
            300,
            40,
        );
        assert!(matches!(q.as_slice(), [Ok(_)]), "{k} waits in line: {q:?}");
    }
    println!(
        "#9143 stand: places told {:?} {:?} {:?}",
        places(&g, 0),
        places(&g, 1),
        places(&g, 2)
    );
    assert_eq!(
        (places(&g, 0), places(&g, 1), places(&g, 2)),
        (vec![1], vec![2], vec![3])
    );
    assert!(
        offers(&g, 0).is_empty(),
        "not offered while a question is up"
    );
    let mut asker = 3;
    for turn in 0..3 {
        // The one who asked takes its question down: the head is offered the stand, and it alone.
        takes_down(&mut g, asker);
        let offered = offers(&g, turn);
        println!("#9143 stand: {turn} is offered {offered:?}");
        assert_eq!(offered.len(), 1, "{turn} is offered once: {offered:?}");
        assert_eq!(offered[0].0, "test:post_question");
        for other in (0..4).filter(|k| *k != turn) {
            assert!(
                other < turn || offers(&g, other).is_empty(),
                "{other} is not offered yet"
            );
            let no = post(&mut g, other, 90 + other as u64, 5).expect_err("out of turn");
            assert!(no.starts_with("place-line-waits"), "{other}: {no}");
        }
        post(&mut g, turn, turn as u64 + 1, 60).expect("the head asks");
        assert_eq!(holding(&g, question_stand(), ":asker", 4), [turn]);
        assert_eq!(shown(&g), Some(words(turn as u64 + 1)), "its own words");
        assert_eq!(ends(&g, turn), [sim::orders::DONE]);
        if turn < 2 {
            assert_eq!(
                places(&g, turn + 1).last(),
                Some(&1),
                "the next is told it is first"
            );
            assert!(
                offers(&g, turn + 1).is_empty(),
                "but not offered the stand while a question is up"
            );
        }
        asker = turn;
    }
    // The line is gone: the stand is anyone's.
    takes_down(&mut g, asker);
    post(&mut g, 3, 7, 60).expect("no line, no refusal");
    assert_eq!(holding(&g, question_stand(), ":asker", 4), [3]);
    g.world.stop();
}

/// One whose Soul's client has been away too long (here 1 s) holds no place in the line: it is out, by name, wherever
/// it stood, and those behind it move up. The others stay.
#[test]
fn i9143_one_whose_client_is_away_too_long_is_out_of_the_line() {
    let mut g = Game::with_stand(by_the_stand());
    g.all(Vec::new(), 20);
    tell(&g.world, (0..4).map(|k| (member(k), true)).collect(), true);
    post(&mut g, 3, 9, 60).expect("a question is up");
    for k in 0..3 {
        let q = g.queue_for(
            k,
            question_stand(),
            "test:post_question",
            Some(ASKER),
            300,
            40,
        );
        assert!(matches!(q.as_slice(), [Ok(_)]), "{k} waits in line: {q:?}");
    }
    // The second's client drops for half the time and comes back: it keeps its place.
    tell(&g.world, vec![(member(1), false)], false);
    g.all(Vec::new(), 10);
    tell(&g.world, vec![(member(1), true)], false);
    g.all(Vec::new(), 40);
    assert!(ends(&g, 1).is_empty(), "back in time");
    // It goes for good.
    tell(&g.world, vec![(member(1), false)], false);
    g.all(Vec::new(), 60);
    println!(
        "#9143 away: 1 ended {:?}; 2 told {:?}",
        ends(&g, 1),
        places(&g, 2)
    );
    assert_eq!(ends(&g, 1), [sim::orders::AWAY]);
    assert_eq!(places(&g, 2), [3, 2], "the one behind it moved up");
    assert!(ends(&g, 0).is_empty() && ends(&g, 2).is_empty());
    g.world.stop();
}

/// A stand kept from a Soul in a closed container says nothing to it of who waits there: its act is refused as any act
/// on a thing it may not see is, with the role full and with the role free and the head offered it, and never by the
/// line's own refusal, whose words count those waiting.
#[test]
fn i9143_a_thing_kept_from_the_asker_says_nothing_of_its_line() {
    let mut g = Game::with_stand_shut(by_the_stand());
    g.all(Vec::new(), 20);
    post(&mut g, 2, 9, 60).expect("an owner's question is up");
    for k in 0..2 {
        let q = g.queue_for(
            k,
            question_stand(),
            "test:post_question",
            Some(ASKER),
            300,
            40,
        );
        assert!(matches!(q.as_slice(), [Ok(_)]), "{k} waits in line: {q:?}");
    }
    let full = post(&mut g, 3, 7, 10).expect_err("kept from it, the role full");
    takes_down(&mut g, 2);
    g.all(Vec::new(), 5);
    assert_eq!(offers(&g, 0).len(), 1, "the head is offered the place");
    let free = post(&mut g, 3, 7, 10).expect_err("kept from it, the place offered to the head");
    println!("#9143 hidden: full {full}; free {free}");
    for said in [&full, &free] {
        assert!(
            !said.contains("place-line-waits") && !said.contains("wait in line"),
            "nothing of the line: {said}"
        );
    }
    assert_eq!(full, free, "the same refusal, whatever the line");
    // The head, which owns the container, still takes its turn.
    post(&mut g, 0, 1, 60).expect("the head asks");
    g.world.stop();
}
