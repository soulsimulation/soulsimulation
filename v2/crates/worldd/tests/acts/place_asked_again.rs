//! #9214: an act that needs a place of its thing empty, and does not take that place itself, while another Soul is on its
//! way there, on a served world (lockstep, 50 ms a tick). Every kind content ships with such a form, read as written: the
//! chair (`push_in`), the bench to repair (`repair`), the practice mat (`unroll`, `roll_up`, `stretch`) and the piano (a
//! duet's two parts need the soloist's place empty). The act goes ahead while the other walks. When the other has taken
//! the place by the time the act lands, it ends with the need's reason and writes nothing; when the act lands first it is
//! done, and the walker gets its place or a reason, and is free to act again.
//! `cargo test -p worldd --test acts place_asked_again -- --nocapture`.
use super::table_leave::{Game, One, band, band_at, member, table_at};
use super::*;

const CHAIR: One = One {
    entry: include_str!("../../../../../content/kinds/seating/chair.json"),
    kind: "eden:chair",
    swaps: &[],
    places: &[(1, [0, 470, 20], [0, 509])],
};

/// Mended with the cup these tests' world has for the hammer, and cracked as built.
const BENCH: One = One {
    entry: include_str!("../../../../../content/kinds/repair/repairable_bench.json"),
    kind: "eden:repairable_bench",
    swaps: &[
        ("eden:hammer", "test:vessel"),
        ("\"default\": \"whole\"", "\"default\": \"cracked\""),
    ],
    places: &[
        (1, [-400, 465, 20], [-400, 600]),
        (2, [400, 465, 20], [400, 600]),
    ],
};

const ROLL: One = One {
    entry: include_str!("../../../../../content/kinds/camp/practice_mat.json"),
    kind: "eden:practice_mat",
    swaps: &[],
    places: &[(1, [0, 20, 0], [0, 1000])],
};

/// The mat, unrolled as built.
const MAT: One = One {
    swaps: &[("\"default\": false", "\"default\": true")],
    ..ROLL
};

/// The soloist's place (1), the treble (2) and the bass (3).
const PIANO: One = One {
    entry: include_str!("../../../../../content/kinds/rest/piano.json"),
    kind: "eden:piano",
    swaps: &[],
    places: &[
        (1, [0, 475, 650], [0, 1100]),
        (2, [190, 475, 650], [190, 1100]),
        (3, [-190, 475, 650], [-190, 1100]),
    ],
};

/// The first field of every one of these kinds' own.
const OWN: u64 = 28;

/// `x` and `z` metres off the thing.
fn off(x: i64, z: i64) -> Vec3 {
    let b = band_at();
    Vec3::new(b.x + x * 1_000_000, 0, b.z + z * 1_000_000)
}

/// The place of the thing `k` is in.
fn place_of(r: &Replica, k: usize) -> Option<u64> {
    match parent(r, member(k)) {
        (Some(p), slot) if p == band() => slot,
        _ => None,
    }
}

fn own(r: &Replica) -> Option<Value> {
    let t = r.tree();
    let node = t.handle(band()).and_then(|h| t.node(h))?;
    node.fields().get(&OWN).cloned()
}

type Answer = Vec<Result<(), String>>;

/// `k`'s act `verb` at the thing, sent now.
fn asks(g: &mut Game, k: usize, verb: &str, ticks: i64) -> impl Fn() -> Answer + use<> {
    g.sent_to(k, verb, Some(band()), BTreeMap::new(), ticks)
}

/// The words an act is refused with as it lands or arrives: the need's reason, `when` it changed, and what to do next.
fn refused(what: &str, answer: Answer, reason: &str, when: &str) {
    println!("#9214 {what}: {answer:?}");
    assert_eq!(answer.len(), 1, "{what}: answered once");
    let why = answer[0].clone().expect_err(what);
    assert!(why.starts_with(&format!("{reason}: ")), "{what}: {why}");
    assert!(
        why.contains(when) && why.contains("; next: "),
        "{what}: {why}"
    );
}

const LANDING: &str = "it changed before you were done";
const ARRIVING: &str = "it changed while you were on your way";

/// Two acts at a new `one`, the second sent `gap` ticks after the first (before it, when negative; in the same tick, when
/// 0), the world run until both are over: their answers, in the order given.
fn two(one: One, starts: [Vec3; 2], acts: [&str; 2], gap: i64, ticks: i64) -> (Game, [Answer; 2]) {
    let mut g = Game::with_one(one, starts.to_vec());
    let k = usize::from(gap < 0);
    let first = asks(&mut g, k, acts[k], gap.abs());
    let then = asks(&mut g, 1 - k, acts[1 - k], ticks);
    let (first, then) = (first(), then());
    let both = if k == 0 { [first, then] } else { [then, first] };
    (g, both)
}

/// One walks 8 m to sit on a chair while another walks 12 m to push it in: it is not pushed in with a Soul on it. Once
/// that Soul has stood up, it is.
#[test]
fn i9214_a_chair_is_not_pushed_in_under_one_who_sat_down_meanwhile() {
    let acts = ["test:sit", "test:push_in"];
    let (mut g, [sits, push]) = two(CHAIR, [off(0, 8), off(0, -12)], acts, 5, 400);
    let r = g.now();
    println!("#9214 the chair: {sits:?}, {push:?}, {:?}", own(&r));
    assert_eq!(sits, vec![Ok(())], "it sits");
    assert_eq!(place_of(&r, 0), Some(1), "in the chair");
    assert_eq!(own(&r), None, "not pushed in under it");
    refused("the push", push, "slot_taken", LANDING);
    g.rise(&[0]);
    let push = asks(&mut g, 1, "test:push_in", 200);
    assert_eq!(push(), vec![Ok(())], "with the chair empty again");
    assert_ne!(own(&g.now()), None, "pushed in");
    g.world.stop();
}

/// The push lands first: it is done, and the one on its way is not left with nothing said. While the one who pushed
/// still stands close behind the seat, the sit waits and both are told once (#8853); once that one has walked off, the
/// other sits, is answered, and can stand up again. A push lands too when the one who set off turned back: the chair is
/// empty.
#[test]
fn i9214_a_chair_is_pushed_in_while_it_is_empty_and_the_walker_is_not_left_waiting() {
    let mut g = Game::with_one(CHAIR, vec![off(0, 14), off(0, -5)]);
    let sits = asks(&mut g, 0, "test:sit", 5);
    let push = asks(&mut g, 1, "test:push_in", 400);
    assert_eq!(push(), vec![Ok(())], "pushed in");
    assert_ne!(own(&g.now()), None);
    let (waits, told) = (
        g.events("souls:place-way-waits").len(),
        g.events("souls:make-way").len(),
    );
    println!("#9214 the push first: waits {waits}, told to move {told}");
    assert_eq!((waits, told), (1, 1), "both told, once");
    assert_eq!(place_of(&g.now(), 0), None);
    let away = g.sent_to(1, "eden:walk", Some(ground()), point(off(3, -5)), 400);
    assert_eq!((away(), sits()), (vec![Ok(())], vec![Ok(())]), "both done");
    assert_eq!(place_of(&g.now(), 0), Some(1), "it has the seat");
    g.rise(&[0]);
    assert_eq!(place_of(&g.now(), 0), None, "and it stands up again");
    g.world.stop();
    let mut g = Game::with_one(CHAIR, vec![off(0, 8), off(0, -12)]);
    let sits = asks(&mut g, 0, "test:sit", 5);
    let push = asks(&mut g, 1, "test:push_in", 40);
    let back = g.sent_to(0, "eden:walk", Some(ground()), point(off(0, 8)), 400);
    println!("#9214 turned back: {:?}, {:?}", sits(), back());
    assert_eq!(push(), vec![Ok(())], "nobody sat");
    assert_ne!(own(&g.now()), None, "pushed in");
    g.world.stop();
}

/// Whichever comes first, by a few ticks: the chair is never pushed in while a body is in it, and both are answered.
#[test]
fn i9214_a_push_and_a_sit_that_meet_never_leave_a_body_in_a_chair_pushed_under_it() {
    let (starts, acts) = ([off(0, 8), off(0, -8)], ["test:sit", "test:push_in"]);
    let sat_at = |r: &Replica| place_of(r, 0).is_some();
    let pushed_at = |r: &Replica| own(r).is_some();
    let mut g = Game::with_one(CHAIR, starts.to_vec());
    assert_eq!(asks(&mut g, 0, acts[0], 300)(), vec![Ok(())]);
    let sat = g.when(sat_at) / 50_000;
    g.world.stop();
    let mut g = Game::with_one(CHAIR, starts.to_vec());
    assert_eq!(asks(&mut g, 1, acts[1], 300)(), vec![Ok(())]);
    let pushed = g.when(pushed_at) / 50_000;
    g.world.stop();
    let mut done = BTreeSet::new();
    for late in [-24, -16, -10, -6, -2, 0, 1, 4, 12] {
        // Alone, the push would land `late` ticks after the body is handed to the seat.
        let (g, [sits, push]) = two(CHAIR, starts, acts, sat + late - pushed, 400);
        println!("#9214 {late} ticks apart: {sits:?}, {push:?}");
        for w in g.after_each_part(|r| (pushed_at(r), sat_at(r))).windows(2) {
            let under = !w[0].0 && w[0].1 && w[1].0;
            assert!(!under, "pushed in under it, {late} ticks apart");
        }
        assert_eq!((sits.len(), push.len()), (1, 1), "both answered: {late}");
        // One asked while the push already has the chair in hand is told so at once.
        if let Err(why) = &sits[0] {
            assert!(why.starts_with("thing-reserved: "), "{late}: {why}");
            assert!(why.contains("; next: "), "{late}: {why}");
            assert_eq!(push, vec![Ok(())], "{late}");
        }
        done.insert(push[0].is_ok());
        g.world.stop();
    }
    assert_eq!(done.len(), 2, "both orders were seen");
}

/// A cracked bench is not mended under one who sat down on it during the six blows; it is while both its places are
/// empty.
#[test]
fn i9214_a_bench_is_not_mended_under_one_who_sat_down_meanwhile() {
    // By the cup.
    let mender = Vec3::new(table_at().x - 1_000_000, 0, table_at().z - 3_000_000);
    let acts = ["test:sit", "test:repair"];
    for (sitter, done) in [(off(-1, 14), false), (off(-1, 40), true)] {
        let mut g = Game::with_one(BENCH, vec![sitter, mender]);
        let cup = g.sent_to(1, "test:pick_it_up", Some(vessel()), BTreeMap::new(), 20);
        assert_eq!(cup(), vec![Ok(())], "it has what it strikes with");
        let sits = asks(&mut g, 0, acts[0], 5);
        let mends = asks(&mut g, 1, acts[1], 900);
        let r = g.now();
        let sits = sits();
        println!("#9214 the bench: {sits:?}, {:?}", own(&r));
        assert_eq!(sits, vec![Ok(())], "answered");
        assert!(place_of(&r, 0).is_some(), "it sits");
        assert_eq!(own(&r).is_some(), done, "mended only while it is empty");
        match done {
            true => assert_eq!(mends(), vec![Ok(())], "mended"),
            false => refused("the repair", mends(), "slot_taken", LANDING),
        }
        g.world.stop();
    }
}

/// A mat is neither unrolled nor rolled up under one who lay down on it (by the body's own lie) meanwhile; it is while
/// nobody lies there.
#[test]
fn i9214_a_mat_is_not_rolled_up_under_one_who_lay_down_meanwhile() {
    for (one, verb) in [(ROLL, "test:unroll"), (MAT, "test:roll_up")] {
        for (lies, done) in [(off(0, 8), false), (off(0, 30), true)] {
            let (g, [lay, rolled]) = two(one, [lies, off(12, 1)], ["eden:lie", verb], 5, 800);
            let r = g.now();
            println!("#9214 {verb}: {lay:?}, {rolled:?}, {:?}", own(&r));
            assert_eq!(lay, vec![Ok(())], "{verb}: it lies down");
            assert_eq!(place_of(&r, 0), Some(1), "{verb}: on the mat");
            assert_eq!(own(&r).is_some(), done, "{verb}: only while it is empty");
            match done {
                true => assert_eq!(rolled, vec![Ok(())], "{verb}"),
                false => refused(verb, rolled, "slot_taken", LANDING),
            }
            g.world.stop();
        }
    }
}

/// `k` holds none of the piano's links and stands.
fn free(r: &Replica, k: usize) {
    assert_eq!(place_of(r, k), None, "{k} stands");
    assert_eq!(r.tree().links_at(member(k)).len(), 0, "{k} holds nothing");
}

/// A soloist takes the middle of the piano's bench while another walks to a duet's part, whose place is within the
/// soloist's: that one is refused as it gets there, stands, and plays once the soloist has left. The other way round the
/// soloist is refused, and takes the duet's other part: with the middle empty, two play.
#[test]
fn i9214_a_duets_part_is_not_taken_beside_a_soloist_who_sat_down_meanwhile() {
    for part in ["test:play_primo", "test:play_secondo"] {
        let starts = [off(-1, 8), off(1, 14)];
        let (mut g, [solo, duet]) = two(PIANO, starts, ["test:play", part], -5, 500);
        let r = g.now();
        println!("#9214 {part}: {solo:?}, {duet:?}");
        assert_eq!(solo, vec![Ok(())], "{part}: the soloist plays");
        assert_eq!(place_of(&r, 0), Some(1), "{part}: in the middle");
        free(&r, 1);
        refused(part, duet, "slot_taken", ARRIVING);
        assert_eq!(asks(&mut g, 0, "test:stop", 200)(), vec![Ok(())]);
        assert_eq!(asks(&mut g, 1, part, 300)(), vec![Ok(())], "{part}: then");
        g.world.stop();
    }
    let starts = [off(-1, 14), off(1, 8)];
    let acts = ["test:play", "test:play_primo"];
    let (mut g, [solo, duet]) = two(PIANO, starts, acts, 5, 500);
    println!("#9214 the duet first: {solo:?}, {duet:?}");
    assert_eq!(duet, vec![Ok(())], "the treble is played");
    free(&g.now(), 0);
    let why = solo[0].clone().expect_err("the soloist");
    assert!(why.contains(ARRIVING) && why.contains("; next: "), "{why}");
    assert_eq!(asks(&mut g, 0, "test:play_secondo", 300)(), vec![Ok(())]);
    let r = g.now();
    assert_eq!((place_of(&r, 0), place_of(&r, 1)), (Some(3), Some(2)));
    g.world.stop();
}

/// A soloist and a duet's part that arrive within a few ticks of each other, and in the same one: never both at the
/// piano, one of them plays, and the other is told why and stands free.
#[test]
fn i9214_a_soloist_and_a_duets_part_that_meet_never_sit_in_each_other() {
    let (starts, acts) = ([off(-1, 8), off(1, 8)], ["test:play", "test:play_primo"]);
    let mut won = Vec::new();
    for gap in [-24, -12, -6, -3, -2, -1, 0, 1, 2, 3, 6, 12, 24] {
        let (g, answers) = two(PIANO, starts, acts, gap, 400);
        println!("#9214 {gap} ticks apart: {answers:?}");
        let both = |r: &Replica| (0..2).all(|k| place_of(r, k).is_some());
        assert!(!g.after_each_part(both).contains(&true), "both sit: {gap}");
        let done: Vec<usize> = (0..2).filter(|k| answers[*k] == vec![Ok(())]).collect();
        assert_eq!(done.len(), 1, "one plays: {gap}, {answers:?}");
        let (r, other) = (g.now(), 1 - done[0]);
        assert!(place_of(&r, done[0]).is_some(), "{gap}");
        free(&r, other);
        let why = answers[other][0].clone().expect_err("the other");
        assert!(why.contains("; next: "), "{gap}: {why}");
        won.push((gap, done[0]));
        g.world.stop();
    }
    // Asked a tick later, one arrives a tick later. So where the one who plays changes between two runs a tick apart, the
    // two arrived in the same tick in one of them: it was the second in it that found the first there.
    println!("#9214 who played, by the ticks apart: {won:?}");
    let turns: Vec<_> = won.windows(2).filter(|w| w[0].1 != w[1].1).collect();
    assert_eq!(turns.len(), 1, "each came first, by its time: {won:?}");
    assert_eq!(turns[0][1].0 - turns[0][0].0, 1, "a tick apart: {won:?}");
}

/// #11253: content's swings, a place on each.
const SWINGS: One = One {
    entry: include_str!("../../../../../content/kinds/play/swings.json"),
    kind: "eden:swings",
    swaps: &[],
    places: &[
        (1, [-700, 580, -60], [-700, 700]),
        (2, [700, 580, -60], [700, 700]),
    ],
};

/// One sits down on a swing, and a friend's push is taken at once: the act of sitting down is over with the seat, so it
/// keeps nobody from the thing. The sitter stays in its place, another takes the other swing, and the way off is as before.
#[test]
fn i11253_a_push_is_taken_as_soon_as_the_friend_sits_on_the_swing() {
    let mut g = Game::with_one(SWINGS, vec![off(-1, 4), off(-2, 4), off(1, 4)]);
    let sits = asks(&mut g, 0, "test:swing", 200);
    let swings = |r: &Replica, k: usize| link_of(r, band(), ":swinger", member(k)).is_some();
    let r = g.now();
    assert_eq!(place_of(&r, 0), Some(1), "on the swing within 10 s");
    assert!(swings(&r, 0), "and its swinger");
    let swing = Value::Array(vec![Value::Bytes(b"swing".to_vec()), Value::Uint(1)]);
    let args = BTreeMap::from([(1, Value::Array(vec![swing]))]);
    let push = g.sent_to(1, "test:push", Some(band()), args, 200)();
    println!(
        "#11253 the push: {push:?}; the one who sat down: {:?}",
        sits()
    );
    assert_eq!(push, vec![Ok(())], "a push by a friend");
    assert_eq!(asks(&mut g, 2, "test:swing", 200)(), vec![Ok(())]);
    let r = g.now();
    assert_eq!((place_of(&r, 0), place_of(&r, 2)), (Some(1), Some(2)));
    assert!(swings(&r, 0) && swings(&r, 2), "both swing");
    assert_eq!(asks(&mut g, 0, "test:get_off", 200)(), vec![Ok(())]);
    let r = g.now();
    assert!(!swings(&r, 0) && swings(&r, 2), "only one got off");
    free(&r, 0);
    g.world.stop();
}
