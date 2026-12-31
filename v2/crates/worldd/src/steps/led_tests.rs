use super::*;

#[test]
fn i9142_a_leader_whose_walk_ends_beside_its_point_is_counted() {
    for (off, walks, counted) in [
        (0, true, false),
        (50_000, true, false),
        (99_000, false, true),
        (250_000, false, true),
        (250_001, false, false),
        (3_000_000, true, true),
    ] {
        assert_eq!(led_on(off, walks), counted, "{off}, {walks}");
    }
}

/// #9201: a leader that shuffles within 100 mm for half a minute is said at 10 s and given up at 30 s; one that
/// comes 100 mm nearer, or is sent to another goal, starts the count again.
#[test]
fn i9201_a_led_walk_that_comes_no_nearer_is_said_at_10_s_and_given_up_at_30_s() {
    let goal = Vec3::new(5_000_000, 0, 0);
    let sec = 1_000_000;
    let mut stall = None;
    let mut said = Vec::new();
    for t in 0..=31 {
        // 70 mm in the first second, then a shuffle of under 100 mm, as the stalled crew of the joined bay did.
        let off = 2_000_000 - 70_000 - (t % 2) * 20_000;
        let seen = led_seen(stall, goal, if t == 0 { 2_000_000 } else { off }, t * sec);
        stall = Some(seen);
        said.push(led_stalled(seen.2, t * sec));
    }
    assert_eq!(
        stall.unwrap().2,
        0,
        "a shuffle does not start the count again"
    );
    assert!(said[..10].iter().all(|s| *s == Stalled::Going));
    assert!(said[10..30].iter().all(|s| *s == Stalled::Said));
    assert_eq!(said[30], Stalled::GivenUp);
    let off = Vec3::new(goal.x + 60_000, 0, goal.z);
    assert_eq!(
        led_seen(stall, off, 1_930_000, 31 * sec).2,
        0,
        "a goal 60 mm off is the same goal"
    );
    let nearer = led_seen(stall, goal, 2_000_000 - LED_NEARER, 31 * sec);
    assert_eq!(nearer.2, 31 * sec, "100 mm nearer starts the count again");
    let other = led_seen(stall, Vec3::new(0, 0, 5_000_000), 2_000_000, 31 * sec);
    assert_eq!(other.2, 31 * sec, "another goal starts the count again");
}

/// A place is passed over with the joins of everyone in the build, one in a role apart from its crew too: were that
/// one left out, it would count as a member that has joined since, and the place be tried again on every pass.
#[test]
fn i9201_a_member_apart_from_the_crew_is_no_new_join() {
    let (mut e, _, _, act) = super::super::turning::support_tests::fixture(None, 400_000);
    let act = act.target.unwrap();
    let all = e.activities.everyone(act).unwrap().to_vec();
    assert!(all.len() > 1);
    e.activities
        .set_apart([all[1].role.clone()].into_iter().collect());
    assert!(e.activities.members(act).unwrap().len() < all.len());
    assert_eq!(
        e.build_joins(act),
        all.iter().map(|m| m.intent).collect::<BTreeSet<_>>()
    );
}
