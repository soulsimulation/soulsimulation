use super::*;

/// #6502: `near_chord` measures a stranger against a segment of a carrier's way round, exactly: strictly within the
/// room is near, at the room or beyond is not; past an end it measures to that end.
#[test]
fn a_body_near_a_carriers_way_round_is_near_and_one_at_the_room_is_not() {
    let (a, b) = (Vec3::new(0, 0, 0), Vec3::new(1_000_000, 0, 0));
    let r = LANDING_ROOM;
    assert!(near_chord(a, b, Vec3::new(500_000, 0, r - 1), r));
    assert!(!near_chord(a, b, Vec3::new(500_000, 0, r), r));
    assert!(near_chord(a, b, Vec3::new(-r + 1, 0, 0), r));
    assert!(!near_chord(a, b, Vec3::new(-r, 0, 0), r));
    assert!(near_chord(a, b, Vec3::new(1_000_000 + r - 1, 0, 0), r));
    assert!(!near_chord(a, b, Vec3::new(1_000_000, 0, r + 1), r));
    // A step of nothing measures to its point.
    assert!(near_chord(a, a, Vec3::new(0, 0, r - 1), r));
    assert!(!near_chord(a, a, Vec3::new(0, 0, r), r));
    // Far, but not too far to square, is not near; too far to square counts as near.
    assert!(!near_chord(a, b, Vec3::new(i64::MAX, 0, i64::MAX), r));
    let min = Vec3::new(i64::MIN, 0, i64::MIN);
    assert!(near_chord(min, min, Vec3::new(i64::MAX, 0, i64::MAX), r));
}
