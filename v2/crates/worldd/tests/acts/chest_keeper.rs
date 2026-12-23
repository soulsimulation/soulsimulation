//! #9526: a chest never stays locked for good. Only the Soul that locked it, its keeper, unlocks it, however far it
//! walks and also after a restart; once that Soul's client is away too long the chest has no keeper, and anybody may.
//! Who sees inside is a link of its own, which ends when its body walks off.
//!
//! `cargo test -p worldd --test acts chest_keeper -- --nocapture`.
use super::*;

/// The chest, 12 m east and 10 m north of the first walker, by the question stand.
pub(super) fn chest() -> Id {
    id(81)
}
pub(super) fn chest_at() -> Vec3 {
    Vec3::new(at1().x + 12_000_000, 0, at1().z + 10_000_000)
}

/// Runs `who`'s act `verb` at the chest from `now` to its end: its answer and the tick.
fn act(
    world: &answers::World,
    now: i64,
    who: Id,
    sequence: u64,
    verb: &str,
) -> (Result<Vec<u64>, String>, i64) {
    let verb = format!("eden:{verb}");
    let bytes = intent_bytes(who, sequence, &verb, Some(chest()), BTreeMap::new());
    let (done, t, _) = run_to(world, now + 2_000, Some((now + 5, bytes)));
    (done.expect("answered"), t)
}

/// The bodies at the other end of the chest's links named `link`.
fn at_chest(r: &Replica, link: &str) -> Vec<Id> {
    let t = r.tree();
    t.links_at(chest())
        .iter()
        .filter(|e| t.ty(e).as_str().ends_with(link))
        .map(|e| e.other)
        .collect()
}

#[test]
fn i9526_a_chest_whose_keeper_is_gone_is_unlocked_by_anybody() {
    const GONE: replica::time::Micros = 1_000_000;
    const TICKS: i64 = 20; // GONE at 50 ms a tick
    let tag = "chest-keeper";
    let (world, store, initial, _) = hall_gone(tag, true, Mem::default(), GONE, None);
    let now = |store: &Mem| replay(&initial, store);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (locked, t) = act(&world, 0, w1(), 1, "lock");
    locked.expect("locked");
    assert_eq!(at_chest(&now(&store), ":keeper"), vec![w1()]);

    // Its keeper walks 22 m off, and the world restarts: it is still the keeper, and nobody else unlocks.
    let to = point(south(22_000_000));
    let walk = intent_bytes(w1(), 2, "eden:walk", Some(ground()), to);
    let (walked, t, _) = run_to(&world, t + 2_000, Some((t + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    let (other, t) = act(&world, t, w2(), 1, "unlock");
    let other = other.expect_err("not its keeper");
    assert!(other.starts_with("not_linked"), "{other}");
    let (other, _) = act(&world, t, w2(), 2, "unlock_unkept");
    let other = other.expect_err("its keeper is in the world");
    assert!(other.starts_with("already_linked"), "{other}");
    world.stop();
    let (world, store, _, _) = hall_gone(tag, true, store, GONE, None);
    let (_, t, _) = run_to(&world, 0, None);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (_, t, _) = run_to(&world, t + 4 * TICKS, None);
    assert_eq!(at_chest(&now(&store), ":keeper"), vec![w1()], "kept");

    // Its client is away too long: the chest has no keeper, stays locked, and the other Soul unlocks and opens it.
    tell(&world, vec![(w1(), false)], false);
    let (_, t, _) = run_to(&world, t + 2 * TICKS, None);
    assert!(at_chest(&now(&store), ":keeper").is_empty(), "let go");
    let why = near_member::told_at(&store, chest(), "souls:activity-ended");
    assert_eq!(why, vec![Some(Value::Text(name("souls:away")))], "told why");
    let (shut, t) = act(&world, t, w2(), 3, "open");
    let shut = shut.expect_err("still locked");
    assert!(shut.starts_with("field_differs"), "{shut}");
    let (free, t) = act(&world, t, w2(), 4, "unlock_unkept");
    free.expect("anybody unlocks it");
    let (open, t) = act(&world, t, w2(), 5, "open");
    open.expect("and opens it");
    assert_eq!(at_chest(&now(&store), ":looker"), vec![w2()]);

    // Whoever looked in and walks off sees inside no more; the lid stays open.
    let to = point(south(22_000_000));
    let walk = intent_bytes(w2(), 6, "eden:walk", Some(ground()), to);
    let (walked, _, _) = run_to(&world, t + 2_000, Some((t + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    assert!(at_chest(&now(&store), ":looker").is_empty(), "out of sight");
    world.stop();
}
