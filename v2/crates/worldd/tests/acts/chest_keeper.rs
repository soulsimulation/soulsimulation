//! #9526: only the Soul that locked a chest, its keeper, unlocks it, however far it walks, after a restart, and however
//! long its client is away: an owner who shuts a laptop for the night finds the chest locked. (A keeper that was removed
//! keeps nothing: `join.rs`.) Who sees inside is a link of its own, which ends when its body walks off. The same of the
//! lockers (#10069).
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
/// The lockers, 4 m east of the chest.
pub(super) fn lockers() -> Id {
    id(82)
}
pub(super) fn lockers_at() -> Vec3 {
    Vec3::new(at1().x + 16_000_000, 0, at1().z + 10_000_000)
}

/// Runs `who`'s act `verb` at `on` from `now` to its end: its answer and the tick.
fn act(
    world: &answers::World,
    on: Id,
    now: i64,
    who: Id,
    sequence: u64,
    verb: &str,
) -> (Result<Vec<u64>, String>, i64) {
    let verb = format!("eden:{verb}");
    let bytes = intent_bytes(who, sequence, &verb, Some(on), BTreeMap::new());
    let (done, t, _) = run_to(world, now + 2_000, Some((now + 5, bytes)));
    (done.expect("answered"), t)
}

/// The bodies at the other end of the links of `on` named `link`.
fn linked(r: &Replica, on: Id, link: &str) -> Vec<Id> {
    let t = r.tree();
    t.links_at(on)
        .iter()
        .filter(|e| t.ty(e).as_str().ends_with(link))
        .map(|e| e.other)
        .collect()
}

#[test]
fn i9526_a_chest_stays_its_keepers_while_its_client_is_away() {
    stays_its_keepers("chest-keeper", chest());
}

#[test]
fn i10069_lockers_stay_their_keepers_while_its_client_is_away() {
    stays_its_keepers("lockers-keeper", lockers());
}

fn stays_its_keepers(tag: &str, on: Id) {
    const GONE: replica::time::Micros = 1_000_000;
    const TICKS: i64 = 20; // GONE at 50 ms a tick
    let (world, store, initial, _) = hall_gone(tag, true, Mem::default(), GONE, None);
    let now = |store: &Mem| replay(&initial, store);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (locked, t) = act(&world, on, 0, w1(), 1, "lock");
    locked.expect("locked");
    assert_eq!(linked(&now(&store), on, ":keeper"), vec![w1()]);

    // Its keeper walks 22 m off, and the world restarts: it is still the keeper, and nobody else unlocks.
    let to = point(south(22_000_000));
    let walk = intent_bytes(w1(), 2, "eden:walk", Some(ground()), to);
    let (walked, t, _) = run_to(&world, t + 2_000, Some((t + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    let (other, t) = act(&world, on, t, w2(), 1, "unlock");
    let other = other.expect_err("not its keeper");
    assert!(other.starts_with("not_linked"), "{other}");
    let (other, _) = act(&world, on, t, w2(), 2, "unlock_unkept");
    let other = other.expect_err("its keeper is in the world");
    assert!(other.starts_with("already_linked"), "{other}");
    world.stop();
    let (world, store, _, _) = hall_gone(tag, true, store, GONE, None);
    let (_, t, _) = run_to(&world, 0, None);
    tell(&world, vec![(w1(), true), (w2(), true)], true);
    let (_, t, _) = run_to(&world, t + 4 * TICKS, None);
    assert_eq!(linked(&now(&store), on, ":keeper"), vec![w1()], "kept");

    // Its client is away far longer than the world waits for anybody else: the lock is still its own.
    tell(&world, vec![(w1(), false)], false);
    let (_, t, _) = run_to(&world, t + 10 * TICKS, None);
    assert_eq!(linked(&now(&store), on, ":keeper"), vec![w1()], "kept");
    let (other, t) = act(&world, on, t, w2(), 3, "unlock_unkept");
    let other = other.expect_err("its keeper is only away");
    assert!(other.starts_with("already_linked"), "{other}");
    tell(&world, vec![(w1(), true)], false);
    let (free, t) = act(&world, on, t, w1(), 3, "unlock");
    free.expect("its keeper is back and unlocks it");
    assert!(linked(&now(&store), on, ":keeper").is_empty(), "given up");
    let (open, t) = act(&world, on, t, w2(), 5, "open");
    open.expect("and anybody opens it");
    assert_eq!(linked(&now(&store), on, ":looker"), vec![w2()]);

    // Whoever looked in and walks off sees inside no more; the lid stays open.
    let to = point(south(22_000_000));
    let walk = intent_bytes(w2(), 6, "eden:walk", Some(ground()), to);
    let (walked, _, _) = run_to(&world, t + 2_000, Some((t + 5, walk)));
    assert!(matches!(walked, Some(Ok(_))), "walked off: {walked:?}");
    assert!(
        linked(&now(&store), on, ":looker").is_empty(),
        "out of sight"
    );
    world.stop();
}
