use super::*;

/// #7576 on a beam between two columns (not the shade): a 2.4 m beam carried along x, its ends at z = ±1.2 m, two
/// 0.1 m columns at x = 0.85 m on its ends' lines, a body's room 0.25 m. The crew walked in to x = 0.6 m stands 0.3 m
/// beyond (the ends at z = ±1.5 m). Walked out to x = 2 m, an end's straight way at its plain place passes the
/// column's room, so the walk keeps the ends beyond; walked on from open ground, they come back in.
#[test]
fn a_beam_walked_out_from_between_its_columns_keeps_its_ends_beyond_until_its_way_is_clear() {
    const SPAN: i64 = 2_400_000;
    const ROOM: i64 = 250_000;
    let column = [850_000, 1_200_000];
    // The back end's straight way, x from `x0` to `x1`, beyond its place by `from` at the start and `out` at the
    // end: whether it keeps clear of the column's room (a 0.1 m square, its centre `column`).
    let way_clear = |x0: i64, x1: i64, from: i64, out: i64| {
        (0..=100).all(|k| {
            let x = x0 + (x1 - x0) * k / 100;
            let z = SPAN / 2 + from + (out - from) * k / 100;
            let (dx, dz) = (
                ((x - column[0]).abs() - 50_000).max(0),
                ((z - column[1]).abs() - 50_000).max(0),
            );
            i128::from(dx).pow(2) + i128::from(dz).pow(2) >= i128::from(ROOM).pow(2)
        })
    };
    let from = 300_000;
    // Walked out to 2 m: back in at once would cross the column's room; half way in, still; kept beyond, clear.
    assert!(!way_clear(600_000, 2_000_000, from, 0));
    assert_eq!(
        least_clear(from, |o| way_clear(600_000, 2_000_000, from, o)),
        from
    );
    // Walked on from 2 m to 3 m, open ground: back to their places.
    assert_eq!(
        least_clear(from, |o| way_clear(2_000_000, 3_000_000, from, o)),
        0
    );
    // The span its ends keep follows: kept beyond on the walk out, eased back in on the next.
    let led = |out_from: i64, out: i64| Led {
        front: Id::new(replica::ids::Scope([1; 16]), 1).expect("an id"),
        walk: Id::new(replica::ids::Scope([1; 16]), 2).expect("an id"),
        turn: None,
        from: 0,
        goal: None,
        out,
        out_from,
    };
    let beyond = SPAN + 2 * from;
    assert_eq!(
        span_kept(SPAN, &led(from, from), SPAN),
        beyond,
        "never pulled in walking out"
    );
    assert_eq!(
        span_kept(SPAN, &led(from, 0), beyond),
        beyond,
        "starts where it stands"
    );
    assert_eq!(
        span_kept(SPAN, &led(from, 0), SPAN),
        SPAN,
        "and comes in to its places"
    );
    assert_eq!(
        span_kept(SPAN, &led(from, 0), SPAN - 100_000),
        SPAN,
        "never nearer than its own span"
    );
    // The walk in that took it beyond: from its places out, as before.
    assert_eq!(span_kept(SPAN, &led(0, from), SPAN), SPAN);
    assert_eq!(span_kept(SPAN, &led(0, from), beyond + 100_000), beyond);
}
