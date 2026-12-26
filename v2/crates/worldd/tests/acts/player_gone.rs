//! A played thing whose player stands at it by a link alone (a music stand; `within_mm`): it is its player's while that
//! Soul is there, and once it has gone (to another stand, away over the ground, its client away, retired) the world ends
//! the link and leaves the thing as its own `stop` would, silent, so the next player can play.
//!
//! `cargo test -p worldd --test acts player_gone -- --nocapture`.
use super::*;

const MUSIC: u64 = 28;

/// Two stands 4 m apart, north-east of the first walker.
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
    println!("first {:?}, second {:?}", shown(&r, near()), shown(&r, far()));
    assert_eq!(shown(&r, near()), silent(), "it went to the other stand");
    assert_eq!(shown(&r, far()), plays(w1(), "happy"));
    let why = Some(Value::Text(name("souls:out-of-reach")));
    assert_eq!(told(&store, near()), vec![why.clone()]);

    let (no, t) = send(&world, t, at(w2(), 1, "eden:play", far()));
    println!("while its player is there: {no:?}");
    no.expect_err("its player is there");
    let walk = intent_bytes(w1(), 3, "eden:walk", Some(ground()), point(south(5_000_000)));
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

/// A player from before a restart keeps the stand while it is there, and frees it by walking off.
#[test]
fn a_player_from_before_a_restart_frees_its_stand_when_it_goes() {
    let (world, store, initial, _) = hall("player-restart", true);
    let (played, _) = send(&world, 0, at(w1(), 1, "eden:play", near()));
    played.expect("plays");
    world.stop();
    let (world, store, _, _) = hall_on("player-restart", true, store);
    let (_, now, _) = run_to(&world, 0, None);
    let (_, now, _) = run_to(&world, now + 20, None);
    assert_eq!(
        shown(&replay(&initial, &store), near()),
        plays(w1(), "calm")
    );
    let walk = intent_bytes(w1(), 2, "eden:walk", Some(ground()), point(south(5_000_000)));
    let (walked, _, _) = run_to(&world, now + 2_000, Some((now + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    assert_eq!(shown(&replay(&initial, &store), near()), silent());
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

/// A player taken out of the world for good leaves the stand free and silent too.
#[test]
fn a_stand_is_free_when_its_player_leaves_the_world() {
    let (world, store, initial, _) = hall("player-retired", true);
    let (played, t) = send(&world, 0, at(w1(), 1, "eden:play", near()));
    played.expect("plays");
    let leave = intent_bytes(w1(), 2, answers::LEAVE, None, BTreeMap::new());
    let (left, t) = send(&world, t, leave);
    left.expect("left the world");
    assert_eq!(shown(&replay(&initial, &store), near()), silent());
    let (played, _) = send(&world, t, at(w2(), 1, "eden:play", near()));
    played.expect("the next player");
    world.stop();
}
