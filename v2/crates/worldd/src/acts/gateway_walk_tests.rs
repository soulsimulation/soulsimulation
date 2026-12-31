use super::*;

#[test]
fn a_gateway_walks_route_time_includes_margin_and_links_with_no_ceiling() {
    let walk = crate::bodies::WALK;
    // 10 s of walking, 5 s of margin, and the ladder's 15 s climb (0.133 N1).
    assert_eq!(walk_span(14_000, 0, walk, walk), 30_000_000);
    assert_eq!(walk_span(14_000, 2, walk, walk), 40_000_000);
    assert!(walk_span(20_000, 0, walk, walk) > 14_000_000);
    assert!(walk_span(70_000, 0, walk, walk) >= 75_000_000);
    // A 600 m route is not capped at the old 180 s: 429 s of walking, plus half again.
    assert!(walk_span(600_000, 0, walk, walk) > 600_000_000);
    assert_eq!(walk_span(u64::MAX, usize::MAX, walk, walk), Micros::MAX);
}

#[test]
fn a_gateway_walks_expected_time_is_its_route_at_its_gait_with_no_margin() {
    // #6621: 14 m at walking pace is 10 s expected; its deadline is 30 s.
    let walk = crate::bodies::WALK;
    assert_eq!(travel_time(14_000, walk), 10_000_000);
    assert!(travel_time(14_000, walk) < walk_span(14_000, 0, walk, walk));
    assert!(travel_time(140_000, crate::bodies::speed(Some("run"))) < travel_time(140_000, walk));
    assert_eq!(travel_time(u64::MAX, 0), Micros::MAX);
}

#[test]
fn trial_0137_a_run_is_told_less_time_than_a_walk_for_the_same_way() {
    // 140 m: 100 s walking, 50 s margin, 15 s ladder. A run's 35 s and 17.5 s margin are under the walking time,
    // so it is given the 100 s a run held to walking pace takes, and the ladder's 15 s.
    let walk = crate::bodies::WALK;
    let span = |gait: Option<&str>| walk_span(140_000, 0, crate::bodies::speed(gait), walk);
    assert_eq!(span(None), 165_000_000);
    assert_eq!(span(Some("run")), 115_000_000);
    assert!(span(Some("jog")) < span(None) && span(Some("run")) <= span(Some("jog")));
    assert!(
        span(Some("wade")) > span(None),
        "a slower gait is given more"
    );
}

/// #8641: in a slow world a run held to that world's walk still ends by its arrival; in a fast one a walker behind a
/// loaded crew, which keeps the engine's own pace, does.
#[test]
fn a_walk_is_never_given_less_than_the_way_behind_the_slowest_walker_of_its_world() {
    let own = crate::bodies::WALK;
    for (walk, run) in [(own / 2, own), (own * 2, own * 2), (own, 4_000_000)] {
        let slowest = travel_time(140_000, walk.min(own));
        assert!(
            walk_span(140_000, 0, run, walk) > slowest,
            "a walk of {walk}"
        );
    }
    // A form's walk: as far as ever in a slow world, and never less time than before.
    let most = [own / 2, own, own * 2].map(walk_most);
    assert_eq!(most, [2 * WALK_MOST, WALK_MOST, WALK_MOST]);
}
