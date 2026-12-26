//! A played thing whose player stands at it by a link alone (a music stand; `within_mm`): it is its player's while that
//! Soul is there, and once it has gone (to another stand, away over the ground, its client away) the world ends
//! the link and leaves the thing as its own `stop` would, silent, so the next player can play.
//!
//! `cargo test -p worldd --test acts player_gone -- --nocapture`.
use super::*;

const MUSIC: u64 = 28;

/// A violin's stand and a keyboard's 4 m apart, north-east of the first walker.
pub(super) fn near() -> Id {
    id(83)
}
pub(super) fn near_at() -> Vec3 {
    Vec3::new(at1().x + 8_000_000, 0, at1().z + 14_000_000)
}
pub(super) fn far() -> Id {
    id(84)
}
pub(super) fn far_at() -> Vec3 {
    Vec3::new(at1().x + 12_000_000, 0, at1().z + 14_000_000)
}

fn at(who: Id, sequence: u64, verb: &str, stand: Id) -> Vec<u8> {
    intent_bytes(who, sequence, verb, Some(stand), BTreeMap::new())
}

/// Who plays at `stand`, and what is heard there (`silent` when never set).
fn shown(r: &Replica, stand: Id) -> (Vec<Id>, String) {
    let t = r.tree();
    let players = (t.links_at(stand).iter())
        .filter(|e| t.ty(e).as_str().ends_with(":player"))
        .map(|e| e.other)
        .collect();
    let n = t.node(t.handle(stand).unwrap()).unwrap();
    let music = match n.fields().get(&MUSIC) {
        Some(Value::Text(v)) => v.as_str().to_owned(),
        None => "silent".to_owned(),
        other => panic!("music {other:?}"),
    };
    let music = music.rsplit(':').next().unwrap_or_default().to_owned();
    (players, music)
}

fn send(world: &answers::World, now: i64, bytes: Vec<u8>) -> (Result<Vec<u64>, String>, i64) {
    let (done, t, _) = run_to(world, now + 600, Some((now + 5, bytes)));
    (done.expect("answered"), t)
}

fn silent() -> (Vec<Id>, String) {
    (vec![], "silent".to_owned())
}
fn plays(who: Id, tune: &str) -> (Vec<Id>, String) {
    (vec![who], tune.to_owned())
}
fn told(store: &Mem, stand: Id) -> Vec<Option<Value>> {
    near_member::told_at(store, stand, "souls:activity-ended")
}

/// One Soul plays one stand and then the other: the first is free and silent at once. Another is refused the second
/// while its player is there, and plays it once the player has walked off. An explicit `stop` is as before.
#[test]
fn a_stand_is_free_and_silent_when_its_player_has_gone() {
    let (world, store, initial, _) = hall("player-gone", true);
    let (played, t) = send(&world, 0, at(w1(), 1, "eden:play", near()));
    played.expect("plays the first");
    let r = replay(&initial, &store);
    assert_eq!(shown(&r, near()), plays(w1(), "calm"));
    let (played, t) = send(&world, t, at(w1(), 2, "eden:play_happy", far()));
    played.expect("plays the second");
    let (_, t, _) = run_to(&world, t + 5, None);
    let r = replay(&initial, &store);
    println!(
        "first {:?}, second {:?}",
        shown(&r, near()),
        shown(&r, far())
    );
    assert_eq!(shown(&r, near()), silent(), "it went to the other stand");
    assert_eq!(shown(&r, far()), plays(w1(), "happy"));
    let why = Some(Value::Text(name("souls:out-of-reach")));
    assert_eq!(told(&store, near()), vec![why.clone()]);

    let (no, t) = send(&world, t, at(w2(), 1, "eden:play", far()));
    println!("while its player is there: {no:?}");
    no.expect_err("its player is there");
    let walk = intent_bytes(
        w1(),
        3,
        "eden:walk",
        Some(ground()),
        point(south(5_000_000)),
    );
    let (walked, t, _) = run_to(&world, t + 2_000, Some((t + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    let r = replay(&initial, &store);
    assert_eq!(shown(&r, far()), silent(), "nobody plays it");
    assert_eq!(told(&store, far()), vec![why]);

    let (played, t) = send(&world, t, at(w2(), 2, "eden:play_sad", far()));
    played.expect("the next player");
    let r = replay(&initial, &store);
    assert_eq!(shown(&r, far()), plays(w2(), "sad"));
    let (stopped, _) = send(&world, t, at(w2(), 3, "eden:stop", far()));
    stopped.expect("stops by its own act");
    assert_eq!(shown(&replay(&initial, &store), far()), silent());
    assert_eq!(told(&store, far()).len(), 1, "an own stop is no ending");
    world.stop();
}

/// The world stops while its player plays, and this test's bodies start again where they first stood, 14 m off: the
/// stand held in the log is free and silent soon after the start.
#[test]
fn a_stand_played_before_a_restart_is_free_when_its_player_is_elsewhere() {
    let (world, store, initial, _) = hall("player-restart", true);
    let (played, _) = send(&world, 0, at(w1(), 1, "eden:play", near()));
    played.expect("plays");
    assert_eq!(
        shown(&replay(&initial, &store), near()),
        plays(w1(), "calm")
    );
    world.stop();
    let (world, store, _, _) = hall_on("player-restart", true, store);
    let (_, now, _) = run_to(&world, 0, None);
    let (_, now, _) = run_to(&world, now + 20, None);
    assert_eq!(shown(&replay(&initial, &store), near()), silent());
    let (played, _) = send(&world, now, at(w2(), 1, "eden:play", near()));
    played.expect("the next player");
    world.stop();
}

/// Its client dropped for a moment changes nothing; away too long, the stand is free and silent.
#[test]
fn a_stand_is_free_when_its_players_client_is_away_too_long() {
    const GONE: replica::time::Micros = 1_000_000;
    const TICKS: i64 = 20; // GONE at 50 ms a tick
    let (world, store, initial, _) = hall_gone("player-away", true, Mem::default(), GONE, None);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (played, t) = send(&world, 0, at(w1(), 1, "eden:play", near()));
    played.expect("plays");
    tell(&world, vec![(w1(), false)], false);
    run_to(&world, t + TICKS / 2, None);
    tell(&world, vec![(w1(), true)], false);
    let (_, t, _) = run_to(&world, t + 4 * TICKS, None);
    assert_eq!(
        shown(&replay(&initial, &store), near()),
        plays(w1(), "calm")
    );
    tell(&world, vec![(w1(), false)], false);
    let (_, t, _) = run_to(&world, t + TICKS + 20, None);
    assert_eq!(shown(&replay(&initial, &store), near()), silent());
    let why = Some(Value::Text(name("souls:away")));
    assert_eq!(told(&store, near()), vec![why]);
    let (played, _) = send(&world, t, at(w2(), 1, "eden:play", near()));
    played.expect("the next player");
    world.stop();
}

/// Whoever the world let begin keeps playing while it stands there, whichever way it came: how far it is from the stand
/// is measured from where its body stands, not from where the world's copy last had it on its walk there. Before, one
/// that came straight up was dropped as it began, and the next was let in beside it.
#[test]
fn a_player_is_kept_whichever_way_it_came() {
    let (world, store, initial, _) = hall("player-comes", true);
    let (mut t, mut sequence, mut played, mut dropped) = (0, 0, 0, Vec::new());
    let mut next = || {
        sequence += 1;
        sequence
    };
    for (stand, at_mm) in [(near(), near_at()), (far(), far_at())] {
        for (x, z) in [
            (0, 5), (2, 5), (4, 4), (5, 2), (5, 0), (4, -4), (0, -5), (-2, -5), (-4, -4), (-5, 0), (-5, 2), (-3, 5), (1, 3), (-1, 7),
        ] {
            let from = Vec3::new(at_mm.x + x * 1_000_000, 0, at_mm.z + z * 1_000_000);
            let walk = intent_bytes(w1(), next(), "eden:walk", Some(ground()), point(from));
            let (walked, now) = send(&world, t, walk);
            t = now;
            if walked.is_err() {
                continue;
            }
            let (began, now) = send(&world, t, at(w1(), next(), "eden:play", stand));
            t = now;
            if began.is_err() {
                continue;
            }
            played += 1;
            t = run_to(&world, t + 20, None).1;
            if shown(&replay(&initial, &store), stand) != plays(w1(), "calm") {
                dropped.push((stand, x, z));
                continue;
            }
            let (stopped, now) = send(&world, t, at(w1(), next(), "eden:stop", stand));
            t = now;
            stopped.expect("stops by its own act");
        }
    }
    println!("played {played} times, dropped as it began: {dropped:?}");
    assert!(played >= 20, "{played}");
    assert!(dropped.is_empty(), "{dropped:?}");
    world.stop();
}
