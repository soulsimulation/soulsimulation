use super::*;

/// 0.133 Q2: a walk to another Soul ends at speaking distance on the walker's side, or along +z with no side.
#[test]
fn beside_a_body_is_speaking_distance_toward_the_walker() {
    let at = Vec3::new(10_000_000, 0, 0);
    assert_eq!(
        beside(at, Some(Vec3::new(0, 0, 0)), SPEAKING),
        Vec3::new(10_000_000 - SPEAKING, 0, 0)
    );
    assert_eq!(
        beside(at, None, SPEAKING),
        Vec3::new(10_000_000, 0, SPEAKING)
    );
    assert_eq!(
        beside(at, Some(at), SPEAKING),
        Vec3::new(10_000_000, 0, SPEAKING)
    );
    let p = beside(at, Some(Vec3::new(13_000_000, 0, 4_000_000)), SPEAKING);
    let d = (i128::from(p.x - at.x).pow(2) + i128::from(p.z - at.z).pow(2)).isqrt() as i64;
    assert!((SPEAKING - 2..=SPEAKING).contains(&d), "{d}");
}
