use super::*;

/// #7584: a carrier walks beside a fed part as a body of its own size class. A post 76 mm square, its face 240 mm
/// off the walk's line: a small body (200 mm) passes it, a standard one (280 mm) does not; 300 mm off, both do.
#[test]
fn a_walk_beside_a_fed_part_is_judged_by_the_walkers_own_class() {
    use replica::kinds::sizes::Size;
    let post = |off: i64| {
        let (x, z) = (1_000_000, off * 1000 + 38_000);
        sim::activity::carry::Fixed::new(vec![[
            [x - 38_000, z - 38_000],
            [x + 38_000, z - 38_000],
            [x + 38_000, z + 38_000],
            [x - 38_000, z + 38_000],
        ]])
    };
    let (a, b) = (Vec3::ZERO, Vec3::new(2_000_000, 0, 0));
    let walks = |off: i64, size: Size| walks_beside(&post(off), a, b, size.radius_mm());
    assert!(walks(240, Size::Small), "a small body passes 240 mm off");
    assert!(!walks(240, Size::Standard), "a standard body does not");
    assert!(
        walks(300, Size::Standard),
        "300 mm off, a standard body passes"
    );
    assert!(!walks(300, Size::Large), "a large one does not");
}

/// Review of #5386: a fed part's holds are said without the carrier who let go; on the way back it is said again
/// only once it reaches its hold from where it stands, and a carrier who has left the crew is never said again.
#[test]
fn a_carrier_who_let_go_is_said_again_only_within_reach_and_only_while_a_member() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let hold = |n| grips::Hold {
        body: id(n),
        grip: format!("g{n}"),
        at: Vec3::ZERO,
        hands: [Vec3::ZERO; 2],
    };
    let holds = |hs: Vec<grips::Hold>| Holds {
        load: id(9),
        phase: grips::CARRY.to_owned(),
        since: 0,
        until: None,
        holds: hs,
    };
    let full = holds(vec![hold(1), hold(2)]);
    let said = holds(vec![hold(1)]);
    let both = [id(1), id(2)];
    let bodies = |h: Vec<grips::Hold>| h.into_iter().map(|h| h.body).collect::<Vec<_>>();
    // On the slide, where it has let go: not said, though it reaches.
    assert_eq!(
        bodies(fed_said(&full, &said, &[id(2)], &both, &|_| true)),
        [id(1)]
    );
    // Back before where it let go: said again only where it reaches its hold.
    assert_eq!(
        bodies(fed_said(&full, &said, &[], &both, &|_| false)),
        [id(1)]
    );
    assert_eq!(
        bodies(fed_said(&full, &said, &[], &both, &|_| true)),
        [id(1), id(2)]
    );
    // One who left the crew meanwhile is not said again, within reach or not.
    assert_eq!(
        bodies(fed_said(&full, &said, &[], &[id(1)], &|_| true)),
        [id(1)]
    );
    let said = holds(vec![hold(2)]);
    assert_eq!(
        bodies(fed_said(&full, &said, &[], &[id(2)], &|_| true)),
        [id(2)]
    );
}
