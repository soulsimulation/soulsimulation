//! #9221: a link whose type says how far its body may be (`within_mm`: the conference's question stand, whose asker is
//! about it within 30 m). An answered question frees the stand; an open one is its asker's while that Soul is there, and
//! the world ends the link once it has walked off (told why) or its client is away too long, also after a restart.
//!
//! `cargo test -p worldd --test acts about_link -- --nocapture`.
use super::*;

const WORDS: u64 = 28;
const PENDING: u64 = 29;
const ANSWERED: u64 = 30;

/// The stand, 8 m east and 10 m north of the first walker: both walkers reach it from where they stand.
pub(super) fn stand() -> Id {
    id(80)
}
pub(super) fn stand_at() -> Vec3 {
    Vec3::new(at1().x + 8_000_000, 0, at1().z + 10_000_000)
}

fn words(n: u64) -> Value {
    Value::Map(BTreeMap::from([(
        replica::audience::REFERENCE,
        id(9_000 + n).to_value(),
    )]))
}

fn ask(who: Id, sequence: u64, n: u64) -> Vec<u8> {
    let pair = Value::Array(vec![Value::Bytes(b"words".to_vec()), words(n)]);
    let args = BTreeMap::from([(1, Value::Array(vec![pair]))]);
    intent_bytes(who, sequence, "eden:post_question", Some(stand()), args)
}

fn at_stand(who: Id, sequence: u64, verb: &str) -> Vec<u8> {
    intent_bytes(who, sequence, verb, Some(stand()), BTreeMap::new())
}

/// Who asks at the stand, its words, and whether a question is up and answered.
fn shown(r: &Replica) -> (Vec<Id>, Option<Value>, bool, bool) {
    let t = r.tree();
    let askers = t
        .links_at(stand())
        .iter()
        .filter(|e| t.ty(e).as_str().ends_with(":asker"))
        .map(|e| e.other)
        .collect();
    let n = t.node(t.handle(stand()).unwrap()).unwrap();
    let is = |f: u64| matches!(n.fields().get(&f), Some(Value::Uint(1)));
    (
        askers,
        n.fields().get(&WORDS).cloned(),
        is(PENDING),
        is(ANSWERED),
    )
}

/// Runs `bytes` from `now` to its end: its answer and the tick.
fn send(world: &answers::World, now: i64, bytes: Vec<u8>) -> (Result<Vec<u64>, String>, i64) {
    let (done, t, _) = run_to(world, now + 300, Some((now + 5, bytes)));
    (done.expect("answered"), t)
}

/// `who` walks 22 m south of the first walker, over 30 m from the stand.
fn walk_off(world: &answers::World, now: i64, who: Id, sequence: u64) -> i64 {
    let to = point(south(22_000_000));
    let walk = intent_bytes(who, sequence, "eden:walk", Some(ground()), to);
    let (walked, t, _) = run_to(world, now + 2_000, Some((now + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    t
}

/// An answered question keeps its words and frees the stand for the next Soul; an open one is refused to others, to
/// post over or to take down, until its asker has gone: then another may take it down, and post.
#[test]
fn i9221_an_answered_question_frees_the_stand_and_an_open_one_is_its_askers_while_it_is_there() {
    let (world, store, initial, _) = hall("about-link", true);
    let (posted, t) = send(&world, 0, ask(w1(), 1, 1));
    posted.expect("posted");
    assert_eq!(
        shown(&replay(&initial, &store)),
        (vec![w1()], Some(words(1)), true, false)
    );
    let (over, t) = send(&world, t, ask(w2(), 1, 2));
    let (down, t) = send(&world, t, at_stand(w2(), 2, "eden:take_down_question"));
    println!("#9221 over an open question: {over:?}; taken down: {down:?}");
    for no in [over, down] {
        let no = no.expect_err("its asker is there");
        assert!(no.starts_with("already_linked"), "{no}");
    }
    let (marked, t) = send(&world, t, at_stand(w1(), 2, "eden:mark_answered"));
    marked.expect("marked");
    assert_eq!(
        shown(&replay(&initial, &store)),
        (vec![], Some(words(1)), true, true),
        "its words stay, marked, and nobody holds the stand"
    );
    let (posted, t) = send(&world, t, ask(w2(), 3, 3));
    posted.expect("the next question takes its place");
    assert_eq!(
        shown(&replay(&initial, &store)),
        (vec![w2()], Some(words(3)), true, false)
    );

    // Its asker goes and never marks it: the question is up, nobody's, and anyone may take it down.
    let t = walk_off(&world, t, w2(), 4);
    let r = replay(&initial, &store);
    let why = near_member::told_at(&store, stand(), "souls:activity-ended");
    println!("#9221 its asker walked off: {:?}, told {why:?}", shown(&r));
    assert_eq!(shown(&r), (vec![], Some(words(3)), true, false));
    assert_eq!(why, vec![Some(Value::Text(name("souls:out-of-reach")))]);
    let (down, t) = send(&world, t, at_stand(w1(), 3, "eden:take_down_question"));
    down.expect("taken down");
    let (askers, _, pending, answered) = shown(&replay(&initial, &store));
    assert_eq!((askers, pending, answered), (vec![], false, false));
    let (posted, _) = send(&world, t, ask(w1(), 4, 4));
    posted.expect("and asked again");
    assert_eq!(
        shown(&replay(&initial, &store)),
        (vec![w1()], Some(words(4)), true, false)
    );
    world.stop();
}

/// A question asked before a restart is still its asker's after it, and ends when that Soul walks off.
#[test]
fn i9221_a_question_asked_before_a_restart_ends_when_its_asker_goes() {
    let (world, store, initial, _) = hall("about-restart", true);
    let (posted, _) = send(&world, 0, ask(w1(), 1, 1));
    posted.expect("posted");
    world.stop();
    let (world, store, _, _) = hall_on("about-restart", true, store);
    let (_, now, _) = run_to(&world, 0, None);
    let (_, now, _) = run_to(&world, now + 20, None);
    assert_eq!(shown(&replay(&initial, &store)).0, vec![w1()], "kept");
    walk_off(&world, now, w1(), 2);
    assert_eq!(
        shown(&replay(&initial, &store)),
        (vec![], Some(words(1)), true, false)
    );
    world.stop();
}

/// Its asker's client away: within the time the question is still its own, after it the stand is free. The body stays.
#[test]
fn i9221_a_question_ends_when_its_askers_client_is_away_too_long() {
    const GONE: replica::time::Micros = 1_000_000;
    const TICKS: i64 = 20; // GONE at 50 ms a tick
    let (world, store, initial, _) = hall_gone("about-away", true, Mem::default(), GONE, None);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (posted, t) = send(&world, 0, ask(w1(), 1, 1));
    posted.expect("posted");
    // dropped for a moment: it keeps its question
    tell(&world, vec![(w1(), false)], false);
    run_to(&world, t + TICKS / 2, None);
    tell(&world, vec![(w1(), true)], false);
    let (_, t, _) = run_to(&world, t + 4 * TICKS, None);
    assert_eq!(shown(&replay(&initial, &store)).0, vec![w1()], "came back");
    tell(&world, vec![(w1(), false)], false);
    let (_, _, _) = run_to(&world, t + TICKS - 2, None);
    assert_eq!(shown(&replay(&initial, &store)).0, vec![w1()], "within it");
    let (_, t, _) = run_to(&world, t + TICKS + 20, None);
    assert!(shown(&replay(&initial, &store)).0.is_empty(), "let go");
    let why = near_member::told_at(&store, stand(), "souls:activity-ended");
    assert_eq!(why, vec![Some(Value::Text(name("souls:away")))], "told why");
    let (posted, _) = send(&world, t, ask(w2(), 1, 2));
    posted.expect("another asks");
    assert_eq!(shown(&replay(&initial, &store)).0, vec![w2()]);
    world.stop();
}

fn conference(tag: &str, store: Mem) -> (answers::World, Mem, Replica, std::path::PathBuf) {
    hall_world(tag, true, store, worldd::away::GONE_AFTER, None, true)
}

fn assemble(world: &answers::World) -> i64 {
    tell(world, vec![(w1(), true), (w2(), true)], true);
    let (heard, t) = send(
        world,
        0,
        intent_bytes(
            w2(),
            1,
            "eden:attend",
            Some(hall_lecture()),
            seat(east_bench(), 1),
        ),
    );
    heard.expect("attended");
    let (spoke, t) = send(world, t, at_talk(w1(), 1, "eden:take_the_lectern"));
    spoke.expect("took the lectern");
    t
}

fn at_talk(who: Id, sequence: u64, verb: &str) -> Vec<u8> {
    intent_bytes(who, sequence, verb, Some(hall_lecture()), BTreeMap::new())
}

fn saved_roles(r: &Replica) -> [Option<Id>; 2] {
    let tree = r.tree();
    let n = tree.node(tree.handle(stand()).unwrap()).unwrap();
    let Some(Value::Array(row)) = n.fields().get(&165) else {
        return [None; 2];
    };
    if row.len() == 1 {
        return [None; 2];
    }
    assert_eq!(row[0], Value::Text(name("souls:while-member")));
    let posted = replica::effects::read_id(&row[1]).unwrap();
    let (_, ends, _, _) = tree
        .link(posted)
        .expect("the stand still holds that question");
    assert_eq!(ends[1], stand());
    assert_eq!(row[2], ends[0].to_value());
    assert_eq!(row[3], hall_lecture().to_value());
    [6, 7].map(|index| {
        row.get(index)
            .map(|id| replica::effects::read_id(id).unwrap())
    })
}

#[test]
fn i9221_two_people_ask_and_mark_at_one_stand_in_a_conference() {
    let (world, store, initial, _) = conference("two-askers", Mem::default());
    let t = assemble(&world);
    let (posted, t) = send(&world, t, ask(w2(), 2, 1));
    posted.expect("listener posts");
    let r = replay(&initial, &store);
    assert!(
        saved_roles(&r).iter().all(Option::is_some),
        "member and lead"
    );
    let (marked, t) = send(&world, t, at_stand(w2(), 3, "eden:mark_answered"));
    marked.expect("first answer");
    let (down, t) = send(&world, t, at_stand(w1(), 2, "eden:take_down_question"));
    assert!(
        down.expect_err("answered words stay")
            .starts_with("field_differs")
    );
    let r = replay(&initial, &store);
    println!("#9221 first answer {:?}", shown(&r));
    assert_eq!(shown(&r), (vec![], Some(words(1)), true, true));
    assert_eq!(saved_roles(&r), [None, None]);
    let (posted, t) = send(&world, t, ask(w1(), 3, 2));
    posted.expect("another Soul posts");
    let r = replay(&initial, &store);
    assert_eq!(shown(&r), (vec![w1()], Some(words(2)), true, false));
    assert!(
        matches!(saved_roles(&r), [Some(_), None]),
        "speaker is the lead"
    );
    let (marked, _) = send(&world, t, at_stand(w1(), 4, "eden:mark_answered"));
    marked.expect("second answer");
    let r = replay(&initial, &store);
    println!("#9221 second answer {:?}", shown(&r));
    assert_eq!(shown(&r), (vec![], Some(words(2)), true, true));
    assert_eq!(saved_roles(&r), [None, None]);
    world.stop();
}

#[test]
fn i9221_leaving_or_ending_the_talk_frees_a_nearby_question_across_restart() {
    for (tag, end, restart) in [
        ("near-leave", false, true),
        ("near-end", true, true),
        ("leave-now", false, false),
        ("end-now", true, false),
    ] {
        let (world, store, initial, _) = conference(tag, Mem::default());
        let t = assemble(&world);
        let (posted, t) = send(&world, t, ask(w2(), 2, 1));
        posted.expect("listener posted");
        let (down, t) = send(&world, t, at_stand(w1(), 2, "eden:take_down_question"));
        down.expect_err("listener is still here");
        let (world, store, t) = if restart {
            world.stop();
            let (world, store, _, _) = conference(tag, store);
            let (_, t, _) = run_to(&world, 0, None);
            tell(&world, vec![(w1(), true), (w2(), true)], true);
            (world, store, t)
        } else {
            (world, store, t)
        };
        let (_, t, _) = run_to(&world, t + 20, None);
        let r = replay(&initial, &store);
        assert_eq!(shown(&r).0, vec![w2()]);
        assert!(saved_roles(&r).iter().all(Option::is_some));
        let verb = if end {
            at_talk(w1(), 3, "eden:step_down")
        } else {
            at_talk(w2(), 3, "eden:leave")
        };
        let (left, t) = send(&world, t, verb);
        left.expect("ended or left");
        let (_, mut t, _) = run_to(&world, t + 5, None);
        if end {
            let (again, now) = send(&world, t, at_talk(w1(), 4, "eden:take_the_lectern"));
            again.expect("another talk at the very same place");
            t = now;
        }
        let r = replay(&initial, &store);
        let why = near_member::told_at(&store, stand(), "souls:activity-ended");
        println!("#9221 {tag} {:?} {why:?}", shown(&r));
        assert_eq!(why, vec![Some(Value::Text(name("souls:membership-ended")))]);
        assert_eq!(shown(&r), (vec![], Some(words(1)), true, false));
        assert_eq!(saved_roles(&r), [None, None]);
        let seq = if end { 5 } else { 3 };
        let (down, t) = send(&world, t, at_stand(w1(), seq, "eden:take_down_question"));
        down.expect("no longer held");
        let (new, _) = send(&world, t, ask(w1(), seq + 1, 2));
        new.expect("next question");
        world.stop();
    }
}

/// A helper stays within 15 m of the line, a caller within 40 m. One body can do both.
#[test]
fn i9221_two_link_limits_are_independent_even_when_the_second_refuses() {
    for (tag, restart, full) in [
        ("two-bounds", false, false),
        ("two-restart", true, false),
        ("two-refused", false, true),
        ("two-refused-restart", true, true),
    ] {
        let (world, store, initial, _) = hall(tag, true);
        let call = |who, n| intent_bytes(who, n, "test:call_here", Some(queue()), BTreeMap::new());
        let help = intent_bytes(w1(), 1, "test:help_here", Some(queue()), BTreeMap::new());
        let (helped, mut t) = send(&world, 0, help);
        helped.expect("near helper");
        if full {
            let (other, at) = send(&world, t, call(w2(), 1));
            other.expect("another caller");
            t = at;
        }
        let (called, t) = send(&world, t, call(w1(), 2));
        if full {
            let why = called.expect_err("already full");
            assert!(why.starts_with("link-full"), "{why}");
        } else {
            called.expect("both links held");
        }
        let count = |r: &Replica| (linked(r, queue(), ":helper"), linked(r, queue(), ":caller"));
        assert_eq!(count(&replay(&initial, &store)), (1, 1));
        let (world, store, t) = if restart {
            world.stop();
            let (world, store, _, _) = hall_on(tag, true, store);
            let (_, t, _) = run_to(&world, 0, None);
            (world, store, t)
        } else {
            (world, store, t)
        };
        walk_off(&world, t, w1(), 3);
        let r = replay(&initial, &store);
        assert_eq!(count(&r), (0, 1), "{tag}");
        let caller = r
            .tree()
            .links_at(queue())
            .iter()
            .find(|e| r.tree().ty(e).as_str() == "test:caller")
            .unwrap();
        assert_eq!(caller.other, if full { w2() } else { w1() });
        world.stop();
    }
}

#[test]
fn i9221_an_existing_talk_takes_a_new_question_after_restart() {
    let tag = "new-post-after-restart";
    let (world, store, initial, _) = conference(tag, Mem::default());
    assemble(&world);
    world.stop();
    let (world, store, _, _) = conference(tag, store);
    let (_, t, _) = run_to(&world, 0, None);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (posted, t) = send(&world, t + 20, ask(w2(), 2, 1));
    posted.expect("listener posts into a talk in progress");
    let r = replay(&initial, &store);
    let roles = saved_roles(&r);
    let asker = r
        .tree()
        .links_at(stand())
        .iter()
        .find(|l| r.tree().ty(l).as_str() == "eden:asker")
        .unwrap();
    for role in roles {
        assert_ne!(role.unwrap().scope(), asker.link.scope());
    }
    let (ended, t) = send(&world, t, at_talk(w1(), 2, "eden:step_down"));
    ended.expect("speaker ends the talk");
    run_to(&world, t + 5, None);
    let r = replay(&initial, &store);
    assert_eq!(shown(&r), (vec![], Some(words(1)), true, false));
    assert_eq!(saved_roles(&r), [None, None]);
    world.stop();
}
