use super::*;

/// #5571: a crew carrying a 2 m board east is stopped before a wall (x 0.6 m to 1.0 m, z -0.5 m to 1.6 m) on its
/// way to a goal 6 m east. A metre north clears the step aside, but the way on from there to the goal meets the
/// wall. With the goal, that point is not named, and every point named leaves the way on clear; without it (as
/// before), it is named first.
#[test]
fn the_points_named_leave_the_way_on_to_the_goal_clear() {
    let load = Load::board();
    let span = sim::activity::carry::SPAN;
    let m = 1_000_000;
    let wall = [
        [600_000, -500_000],
        [1_000_000, -500_000],
        [1_000_000, 1_600_000],
        [600_000, 1_600_000],
    ];
    let fixed = Fixed::new(vec![wall]);
    let from: Ends = ([0, 0], [-span, 0]);
    let bodies = [from.0, from.1];
    let goal: Ends = ([6 * m, 0], [6 * m - span, 0]);
    let at = (Vec3::ZERO, &bodies[..], &[][..]);
    assert!(
        !swing_clear(&fixed, &load, from, goal, true, &[], &[]),
        "the straight way meets the wall"
    );
    let before = clear_aside(&fixed, (&load, &[]), from, [1, 0], at, None, (&[], &[]));
    assert_eq!(
        before.first(),
        Some(&[0, m]),
        "as before: a metre north first: {before:?}"
    );
    let named = clear_aside(
        &fixed,
        (&load, &[]),
        from,
        [1, 0],
        at,
        Some((goal, true)),
        (&[], &[]),
    );
    let first = ([0, m], [-span, m]);
    assert!(
        !swing_clear(&fixed, &load, first, goal, true, &[], &[]),
        "north: the way on meets the wall"
    );
    assert!(
        !named.is_empty() && !named.contains(&[0, m]),
        "not north: {named:?}"
    );
    for p in &named {
        let shifted = ([p[0], p[1]], [p[0] - span, p[1]]);
        assert!(
            swing_clear(&fixed, &load, shifted, goal, true, &[], &[]),
            "{p:?}: the way on is clear"
        );
    }
}
