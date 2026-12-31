use super::*;

/// #5441: a back 1.1 m further from its front than the 2 m span at the lift is the carrier off its place, its place
/// 2 m behind the front on their line; a side 1.2 m off its place is worse; the set-down's fields name the worst.
#[test]
fn a_carrier_off_its_place_is_named_with_how_far_and_its_place() {
    let mut mint = Minter::new(Scope([7; 16]));
    let mut id = || mint.mint().unwrap();
    let (front, back, side, stand) = (id(), id(), id(), id());
    let (f, k) = (Vec3::new(3_100_000, 0, 0), Vec3::ZERO);
    let o = off_place(
        (2_000_000, &[]),
        [(front, f), (back, k)],
        &BTreeMap::new(),
        Some(front),
    );
    assert_eq!(
        (o.who, o.over, o.at, o.place),
        (back, 1_100_000, k, Vec3::new(1_100_000, 0, 0))
    );
    let fields = off_fields(&o, Some(stand));
    assert_eq!(
        fields,
        BTreeMap::from([
            (4, back.to_value()),
            (5, Value::Uint(1_100_000)),
            (6, stand.to_value())
        ])
    );
    assert!(
        !off_fields(&o, None).contains_key(&6),
        "nothing in its way: no field 6"
    );
    // A side placed 0.6 m across the line at the lift, now 1.8 m across: 1.2 m off, worse than the back.
    let at = BTreeMap::from([(side, Vec3::new(1_550_000, 0, 1_800_000))]);
    let o = off_place(
        (2_000_000, &[(side, [0, 600_000])]),
        [(front, f), (back, k)],
        &at,
        Some(front),
    );
    // Its place is kept from the front, as `carry_follows` keeps it: 1 m behind the front, 0.6 m across.
    assert_eq!(
        (o.who, o.over, o.place),
        (side, 1_200_000, Vec3::new(2_100_000, 0, 600_000))
    );
    // A side leads (#5373) and the front is held 0.9 m short of its place while the back keeps its own: the front
    // is named, never the leader.
    let (f, k) = (Vec3::new(1_100_000, 0, 0), Vec3::ZERO);
    let at = BTreeMap::from([(side, Vec3::new(1_000_000, 0, 600_000))]);
    let o = off_place(
        (2_000_000, &[(side, [0, 600_000])]),
        [(front, f), (back, k)],
        &at,
        Some(side),
    );
    assert_eq!(
        (o.who, o.over, o.place),
        (front, 900_000, Vec3::new(2_000_000, 0, 0))
    );
}
