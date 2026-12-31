use super::*;
use crate::assembly::{Carrier, HOLD_BELOW, out_of_reach, reach_standing};

/// The end steps in #9353 clear the exit but outrun the seated load.
/// A second shape has two authored contacts. Only the far one misses.
#[test]
fn i9353_grip_reach_includes_the_seat_and_both_ends_of_each_step() {
    use replica::pose::Quat;
    let mut mint = Minter::new(Scope([0x74; 16]));
    let a = mint.mint().unwrap();
    let b = mint.mint().unwrap();
    let old = [
        (a, Vec3::new(-400_000, 0, 514_000)),
        (b, Vec3::new(-400_000, 0, -515_000)),
    ];
    let from = (Vec3::new(0, 551_000, 0), Quat::IDENTITY);
    let mut taken = crate::assembly::Taken {
        from,
        to: (Vec3::new(-400_000, 1_101_000, -500), Quat::IDENTITY),
        lay: from,
        carriers: old
            .iter()
            .map(|(body, feet)| Carrier {
                body: *body,
                feet: *feet,
                grip: Vec3::ZERO,
                hands: None,
                more: 0,
                reach: 2_000_000,
            })
            .collect(),
        held: false,
        rested: false,
    };
    assert!(ends_reach(&taken, old, None));
    taken.carriers[0].feet.z += 120_000;
    taken.carriers[1].feet.z -= 120_000;
    assert!(out_of_reach(&taken.carriers, taken.to).is_ok());
    assert!(!ends_reach(&taken, old, None));
    for (c, (_, feet)) in taken.carriers.iter_mut().zip(old) {
        c.feet = feet;
    }
    let hands = |z| Some([Vec3::new(0, 0, z), Vec3::new(0, 0, -z)]);
    taken.carriers[0].hands = hands(59_000);
    assert!(ends_reach(&taken, old, None));
    taken.carriers[0].hands = hands(61_000);
    assert!(!ends_reach(&taken, old, None));
    taken.carriers[0].hands = None;
    let moved = [(a, Vec3::new(-400_000, 0, 634_000)), old[1]];
    assert!(!ends_reach(&taken, moved, None));

    let mut edge = taken.carriers[0];
    edge.feet = Vec3::ZERO;
    let pose = |x, z| (Vec3::new(x, 551_000, z), Quat::IDENTITY);
    let feet = [(a, Vec3::ZERO), (b, Vec3::ZERO)];
    let exact = pose(700_000, 0);
    assert!(reach_leg(&[edge], feet, None, exact, exact));
    // sqrt truncates to 700,000, but the point is outside.
    assert!(!reach_leg(&[edge], feet, None, exact, pose(700_000, 1)));
    // Both endpoints fit. At halfway truncation leaves x unchanged
    // while z has already moved out of the disc.
    let near = pose(699_999, 1_000);
    assert!(reach_leg(&[edge], feet, None, near, near));
    let half = sim::activity::carry::between(exact, near, (0, 100_000), 50_000).unwrap();
    assert_eq!(half, pose(700_000, 500));
    assert!(!reach_leg(&[edge], feet, None, exact, near));
    assert!(!reach_leg(
        &[edge],
        feet,
        None,
        exact,
        (exact.0, Quat::from_yaw_mdeg(1_000).unwrap())
    ));
    // Unrelated x/z extrema make the enclosing rectangle too large.
    assert!(reach_leg(
        &[edge],
        feet,
        None,
        pose(650_000, 100_000),
        pose(100_000, 650_000)
    ));
    edge.feet = Vec3::new(550_000, 0, -550_000);
    let held = pose(650_000, 100_000);
    let walk = |speed| crate::assembly::Walk {
        body: a,
        from: Vec3::ZERO,
        to: edge.feet,
        speed,
    };
    let walks = [walk(500_000), walk(400_000)];
    assert_eq!(unseat_stride(Some(50_000), &walks), Some(20_000));
    for dt in [None, Some(0), Some(5)] {
        assert!(!reach_leg(
            &[edge],
            feet,
            unseat_stride(dt, &walks),
            held,
            held
        ));
    }
    assert!(reach_leg(
        &[edge],
        feet,
        unseat_stride(Some(125_000), &walks),
        held,
        held
    ));
}

/// #5434: a holder the world walks beside its part (a track that is no link's) still stands and holds; one
/// crossing a link (a ladder, a stair) does not. Read as any carried body before, a put whose holder the world
/// was stepping would have been refused part way.
#[test]
fn a_holder_the_world_walks_still_holds_and_one_crossing_a_link_does_not() {
    use replica::pose::{Frame, Pose, Quat, Support};
    let mut mint = Minter::new(Scope([0x55; 16]));
    let mut id = || mint.mint().unwrap();
    let (ground, walked, crossing, still, link) = (id(), id(), id(), id(), id());
    let leg = |n: &str| replica::bodies::Resource {
        name: Name::new(n).expect("a fixed name"),
        class: replica::bodies::Class::Locomotion,
        slot: None,
    };
    let family = || replica::bodies::Family {
        name: Name::new("souls:humanoid").expect("a fixed name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    };
    let mut c = Controller::new();
    for (k, b) in [walked, crossing, still].into_iter().enumerate() {
        let body = sim::mover::Body {
            height_mm: 1_700,
            id: b,
            pose: Pose {
                frame: Frame {
                    node: ground,
                    slot: None,
                },
                position: Vec3::new(k as i64 * 2_000_000, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
            linear: Vec3::ZERO,
            piece: 0,
            tri: 0,
        };
        c.add(family(), body).expect("added");
    }
    let track = |at: i64, link: Option<Id>| sim::controller::Track {
        link,
        line: vec![Vec3::new(at + 500_000, 0, 0)],
        speed: 1_000_000,
        to: ground,
        arrive: None,
        hold: false,
    };
    c.carry(walked, track(0, None))
        .expect("walked by the world");
    c.carry(crossing, track(2_000_000, Some(link)))
        .expect("on a link");
    assert!(c.carried(walked) && c.carried(crossing) && !c.carried(still));
    assert!(stands_to_hold(&c, still), "one that stands");
    assert!(stands_to_hold(&c, walked), "one the world walks");
    assert!(!stands_to_hold(&c, crossing), "one crossing a link");
}

/// #5434: the roles apart from a crew are the ones the entries say (`crew: false`), by full name. Content's carry
/// states one, its `stay`; no other role of it is apart.
#[test]
fn the_entries_say_which_roles_are_apart_from_the_crew() {
    let path = format!(
        "{}/../../../content/kinds/construction/carry.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let carry = replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let other = replica::rules::json::parse(
        r#"{"kind":"test:talk","roles":{"a":{"need":"required"},"b":{"crew":true}}}"#,
    )
    .unwrap();
    let entries = Json::Obj(vec![("carry".into(), carry), ("talk".into(), other)]);
    let stay = Name::new("mars:stay").unwrap();
    assert_eq!(apart_roles(&entries), BTreeSet::from([stay]));
}

/// #5434: how far down a member reaches, and who reaches nothing. A member standing on a deck 2.4 m up, 0.3 m
/// from a hold: a hold 0.4 m below its feet is reached; one 0.5 m below, and one 1 m below, are refused
/// `part.grip-out-of-reach` (main: any hold below the feet passed). One that does not stand on a floor (seated, on
/// a ladder) reaches no hold at any height. A member on the ground under the same hold reaches it as before.
#[test]
fn a_hold_half_a_metre_below_the_feet_is_out_of_reach_and_one_not_standing_reaches_nothing() {
    const M: i64 = 1_000_000;
    let body = Id::new(Scope([0x54; 16]), 1).unwrap();
    let on_deck = |reach: i64| Carrier {
        body,
        feet: Vec3::new(300_000, 2_400_000, 0),
        more: 0,
        reach,
        grip: Vec3::ZERO,
        hands: None,
    };
    let hold_at = |y: i64| (Vec3::new(0, y, 0), replica::pose::Quat::IDENTITY);
    let stands = on_deck(reach_standing(true, 2 * M));
    assert!(out_of_reach(&[stands], hold_at(2_400_000 - 400_000)).is_ok());
    assert!(out_of_reach(&[stands], hold_at(2_400_000 + M)).is_ok());
    for below in [HOLD_BELOW, M] {
        let r = out_of_reach(&[stands], hold_at(2_400_000 - below)).unwrap_err();
        assert_eq!(r.name, "part.grip-out-of-reach");
        assert!(r.detail.contains("below the feet"), "{}", r.detail);
    }
    let seated = on_deck(reach_standing(false, 2 * M));
    for y in [2_000_000, 2_400_000, 3_000_000] {
        let r = out_of_reach(&[seated], hold_at(y)).unwrap_err();
        assert_eq!(r.name, "part.grip-out-of-reach");
        assert!(r.detail.contains("reaches no hold"), "{}", r.detail);
    }
    let below = Carrier {
        feet: Vec3::new(300_000, 0, 0),
        ..stands
    };
    assert!(out_of_reach(&[below], hold_at(1_900_000)).is_ok());
    assert!(out_of_reach(&[below], hold_at(2_100_000)).is_err());
}
