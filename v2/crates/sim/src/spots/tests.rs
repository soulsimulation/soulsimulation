//! C15 (#3447): [`within`], the place a body acts from at a point it cannot stand on, on a plain ground with one
//! square block on it.

use super::*;

/// Open ground, but no standing within `half` (µm) of the origin across x and z; every walk is straight.
struct Block {
    half: i64,
}

impl Ground for Block {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        (p.x.abs() > self.half || p.z.abs() > self.half).then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
}

const REACH: i64 = 1_300_000;

fn node() -> Id {
    Id::new(replica::ids::Scope([0xc1; 16]), 1).expect("an id")
}

fn target(x: i64) -> Target {
    Target::new(node(), Vec3::new(x, 0, 0))
}

#[test]
fn a_point_a_body_can_stand_on_is_its_own_place() {
    let mut g = Block { half: 1_000_000 };
    let t = target(2_000_000);
    assert_eq!(within(&mut g, t, REACH, None), Some(t.point()));
}

#[test]
fn a_point_with_no_room_is_acted_at_from_the_nearest_place_within_reach_on_the_askers_side() {
    let mut g = Block { half: 1_000_000 };
    let t = target(0);
    for side in [1, -1] {
        let from = Some((node(), Vec3::new(side * 5_000_000, 0, 0)));
        let p = within(&mut g, t, REACH, from).expect("a place within reach");
        assert!(g.stand(node(), p).is_some(), "a body stands there: {p:?}");
        assert!(flat(p, t.point()) <= REACH, "within reach: {p:?}");
        assert!(p.x * side > 1_000_000, "on the asker's side: {p:?}");
        assert_eq!(
            within(&mut g, t, REACH, from),
            Some(p),
            "the same every time"
        );
    }
    // With no asker, by the gap alone: the first ring clear of the block.
    let p = within(&mut g, t, REACH, None).expect("a place within reach");
    assert!(
        (1_099_000..=1_100_000).contains(&flat(p, t.point())),
        "{p:?}"
    );
}

/// 0.133 Q1: a walk to the middle of a pond wider than the rings (no standing within 10 m) has places on the first
/// ring past it that has any, its bank; one with none out to [`OVERFLOW`] still has none.
#[test]
fn a_target_wider_than_the_rings_has_places_on_its_nearest_bank() {
    let pond = Block { half: 10_000_000 };
    let tb = Table::new(&pond, target(0));
    assert!(!tb.places.is_empty(), "places on the bank");
    let nearest = tb
        .places
        .iter()
        .map(|p| flat(p.at, Vec3::ZERO))
        .min()
        .expect("a place");
    assert!(
        (10_000_000..=10_000_000 + 2 * PITCH).contains(&nearest),
        "{nearest}"
    );
    assert!(tb.places.iter().all(|p| pond.stand(node(), p.at).is_some()));
    assert!(
        tb.places.iter().all(|p| i64::from(p.ring) > RINGS),
        "only past the rings"
    );
    let sea = Block {
        half: OVERFLOW + PITCH,
    };
    assert!(
        Table::new(&sea, target(0)).places.is_empty(),
        "none out to the overflow's reach"
    );
    // a target with places on its rings keeps exactly those
    let lawn = Block { half: 1_000_000 };
    assert!(
        Table::new(&lawn, target(0))
            .places
            .iter()
            .all(|p| i64::from(p.ring) <= RINGS)
    );
}

#[test]
fn a_point_with_no_place_within_reach_has_none() {
    let mut g = Block { half: 1_400_000 };
    let from = Some((node(), Vec3::new(5_000_000, 0, 0)));
    assert_eq!(within(&mut g, target(0), REACH, from), None);
    assert_eq!(within(&mut g, target(0), REACH, None), None);
}

#[test]
fn mixed_classes_share_physical_holders_across_different_candidate_keys() {
    struct Open;
    impl ClassGround for Open {
        fn stand(&self, _: Size, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
            Some((p, p))
        }
        fn passage(&self, _: Size, _: Id, _: Vec3) -> bool {
            false
        }
        fn walk(&mut self, _: Size, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
            Some(flat(a, b))
        }
    }
    let id = |n| Id::new(replica::ids::Scope([0x65; 16]), n).unwrap();
    let ask = |n| Ask {
        who: id(n),
        order: id(n + 100),
        node: node(),
        from: Vec3::new(-5_000_000, 0, 0),
        target: target(0),
        carried: false,
    };
    let asks = vec![
        (ask(1), Size::Giant),
        (ask(2), Size::Giant),
        (ask(3), Size::Small),
        (ask(4), Size::Standard),
        // #6268: two medium bodies keep both radii and the slack from each other and from every other class.
        (ask(5), Size::Medium),
        (ask(6), Size::Medium),
    ];
    let mut spots = Spots::new();
    spots.write_sized(&mut Open, &asks, &[], 0).unwrap();
    for (i, (a, sa)) in asks.iter().enumerate() {
        let pa = spots.of(a.who, &a.target).unwrap().unwrap();
        for (b, sb) in &asks[i + 1..] {
            let pb = spots.of(b.who, &b.target).unwrap().unwrap();
            let clearance = (sa.radius_mm() + sb.radius_mm() + 140) * 1000;
            assert!(
                flat(pa, pb) >= clearance,
                "mixed footprints cannot share a physical spot"
            );
        }
    }
    let before: Vec<_> = asks
        .iter()
        .map(|(a, _)| spots.of(a.who, &a.target))
        .collect();
    spots.invalidate_geometry();
    spots.write_sized(&mut Open, &asks, &[], 1).unwrap();
    assert_eq!(
        asks.iter()
            .map(|(a, _)| spots.of(a.who, &a.target))
            .collect::<Vec<_>>(),
        before,
        "cache rebuild preserves the one physical reservation set"
    );
}

/// #5617: a body standing on a target's point that holds no place there (its grant lost at a restart, its walk ended
/// short) keeps both radii from the asker, as a holder of another target does; one the ground gives no start keeps
/// none. (A seated body is left out before this, by having no mark; here a raised point stands in for one.)
#[test]
fn a_body_standing_with_no_place_keeps_its_room_from_an_asker() {
    struct Open;
    impl ClassGround for Open {
        fn stand(&self, _: Size, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
            (p.y == 0).then_some((p, p))
        }
        fn passage(&self, _: Size, _: Id, _: Vec3) -> bool {
            false
        }
        fn walk(&mut self, _: Size, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
            Some(flat(a, b))
        }
    }
    let id = |n| Id::new(replica::ids::Scope([0x56; 16]), n).unwrap();
    let ask = Ask {
        who: id(1),
        order: id(101),
        node: node(),
        from: Vec3::new(-5_000_000, 0, 0),
        target: target(0),
        carried: false,
    };
    // Both radii, as a holder of another target keeps (#5605).
    let room = 2 * Size::Standard.radius_mm() * 1000;
    let at = |others: &[(Id, Id, Vec3, Size)]| {
        let mut spots = Spots::new();
        spots
            .write_sized(&mut Open, &[(ask, Size::Standard)], others, 0)
            .unwrap();
        spots.of(ask.who, &ask.target).unwrap().unwrap()
    };
    assert_eq!(at(&[]), Vec3::ZERO, "a free point is the asker's own");
    let standing = at(&[(id(2), node(), Vec3::ZERO, Size::Standard)]);
    assert!(flat(standing, Vec3::ZERO) >= room, "{standing:?}");
    let seated = at(&[(id(2), node(), Vec3::new(0, 470_000, 0), Size::Standard)]);
    assert_eq!(seated, Vec3::ZERO, "a seated body holds no ground place");
}

/// #6950: a member at rest of the activity whose place is asked keeps a body's room from it, as every body at rest
/// does (#5617), but the place is the asker's stepped straight off the member by at most [`NUDGE`] when that clears
/// it: 460 mm from a standard member, the place is granted 100 mm off it, 560 mm from the member. Nearer (300 mm), a
/// larger member, a stranger, a member of another activity, or a member asked by one of no activity keep the place:
/// the asker is granted another, a body's room away.
#[test]
fn a_co_member_at_rest_keeps_its_room_and_the_place_is_nudged_off_it() {
    let id = |n| Id::new(replica::ids::Scope([0x69; 16]), n).unwrap();
    let (activity, other) = (id(100), id(200));
    let ask = Ask {
        who: id(1),
        order: id(101),
        node: node(),
        from: Vec3::new(-5_000_000, 0, 0),
        target: target(0),
        carried: false,
    };
    let room = |s: Size| {
        let extra = if s == Size::Standard { 0 } else { 140 };
        (Size::Standard.radius_mm() + s.radius_mm() + extra) * 1000
    };
    let resting = |x, size| [(id(2), node(), Vec3::new(x, 0, 0), size)];
    let at = |of: &[(Id, Id)], x, size| {
        let mut spots = Spots::new();
        spots.places_of = of.iter().copied().collect();
        spots
            .write_sized(
                &mut Open6040,
                &[(ask, Size::Standard)],
                &resting(x, size),
                0,
            )
            .unwrap();
        spots.of(ask.who, &ask.target).unwrap().unwrap()
    };
    let both = [(id(1), activity), (id(2), activity)];
    let p = at(&both, 460_000, Size::Standard);
    assert_eq!(
        p,
        Vec3::new(-100_001, 0, 0),
        "a co-member 460 mm off: nudged 100 mm"
    );
    assert!(flat(p, Vec3::new(460_000, 0, 0)) >= room(Size::Standard));
    assert!(flat(p, Vec3::ZERO) <= NUDGE);
    for (of, x, size, why) in [
        (
            both.to_vec(),
            300_000,
            Size::Standard,
            "a co-member 300 mm off",
        ),
        (both.to_vec(), 460_000, Size::Large, "a larger co-member"),
        (
            vec![],
            460_000,
            Size::Standard,
            "a stranger, asked by a stranger",
        ),
        (
            vec![(id(1), activity)],
            460_000,
            Size::Standard,
            "a stranger",
        ),
        (
            vec![(id(1), activity), (id(2), other)],
            460_000,
            Size::Standard,
            "a member of another activity",
        ),
        (
            vec![(id(2), activity)],
            460_000,
            Size::Standard,
            "a member, asked by one of no activity",
        ),
    ] {
        let p = at(&of, x, size);
        // #7483: a place kept for another's room is left for the nearest fine place, not a full ring.
        assert!(
            flat(p, Vec3::ZERO) >= NEAR_PITCH,
            "{why}: another place: {p:?}"
        );
        assert!(flat(p, Vec3::new(x, 0, 0)) >= room(size), "{why}: {p:?}");
    }
}

/// #6950, the read's ask: the point a place is stepped to is tested by every rule that keeps a place, not only by the
/// bodies at rest. A co-member 460 mm off steps the place 100 mm away, as above. With a crew's member holding a claim
/// (#6940) 350 mm off the place on the other side, the stepped point would stand 250 mm from it, inside the walk's
/// room: the place is kept and the asker stands elsewhere, clear of both. And a second walker of the activity, whose
/// own place lies 500 mm from the first's (spaced by the activity, so free of it), is not granted it once the first
/// was stepped 100 mm toward it: the two stand a body's room apart.
#[test]
fn a_stepped_place_is_tested_by_every_rule_that_keeps_a_place() {
    let id = |n| Id::new(replica::ids::Scope([0x69; 16]), n).unwrap();
    let activity = id(100);
    let ask = |who: u64, x: i64| Ask {
        who: id(who),
        order: id(100 + who),
        node: node(),
        from: Vec3::new(-5_000_000, 0, 0),
        target: Target::new(node(), Vec3::new(x, 0, 0)),
        carried: false,
    };
    let member = Vec3::new(460_000, 0, 0);
    let resting = [(id(2), node(), member, Size::Standard)];
    let body = 2 * Size::Standard.radius_mm() * 1000;
    let of = |who: &[u64]| who.iter().map(|w| (id(*w), activity)).collect();

    // A claim holder beside the stepped point.
    let holder = Vec3::new(-350_000, 0, 0);
    let first = ask(1, 0);
    let mut spots = Spots::new();
    spots.places_of = of(&[1, 2]);
    spots.holding = vec![(id(3), node(), holder, Size::Standard)];
    spots
        .write_sized(&mut Open6040, &[(first, Size::Standard)], &resting, 0)
        .unwrap();
    let p = spots.of(first.who, &first.target).unwrap().unwrap();
    assert!(flat(p, holder) >= HOLDER_ROOM, "clear of the holder: {p:?}");
    assert!(flat(p, member) >= body, "clear of the member: {p:?}");
    assert!(flat(p, Vec3::ZERO) >= NEAR_PITCH, "another place: {p:?}");

    // A second walker whose place the activity put 500 mm from the first's.
    let second = ask(4, -500_000);
    let mut spots = Spots::new();
    spots.places_of = of(&[1, 2, 4]);
    spots
        .write_sized(
            &mut Open6040,
            &[(first, Size::Standard), (second, Size::Standard)],
            &resting,
            0,
        )
        .unwrap();
    let a = spots.of(first.who, &first.target).unwrap().unwrap();
    let b = spots.of(second.who, &second.target).unwrap().unwrap();
    assert_eq!(a, Vec3::new(-100_001, 0, 0), "the first is stepped 100 mm");
    assert!(
        flat(a, b) >= body,
        "the two stand a body's room apart: {a:?}, {b:?}"
    );
    // Unstepped, the activity's own spacing stands: no member at rest, both on their places.
    let mut spots = Spots::new();
    spots.places_of = of(&[1, 4]);
    spots
        .write_sized(
            &mut Open6040,
            &[(first, Size::Standard), (second, Size::Standard)],
            &[],
            0,
        )
        .unwrap();
    assert_eq!(
        (
            spots.of(first.who, &first.target).unwrap().unwrap(),
            spots.of(second.who, &second.target).unwrap().unwrap()
        ),
        (Vec3::ZERO, Vec3::new(-500_000, 0, 0)),
        "unstepped places keep the activity's spacing"
    );
}

/// #6040: open ground, every walk straight.
struct Open6040;
impl ClassGround for Open6040 {
    fn stand(&self, _: Size, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        (p.y == 0).then_some((p, p))
    }
    fn passage(&self, _: Size, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Size, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
}

/// #6040: a body at rest on the target's own spot, and fourteen round it 1.3 m out, 0.58 m between neighbours: the
/// places of ring 1 (0.7 m out) are free of them all but walled in.
fn ring_6040() -> Vec<(Id, Id, Vec3, Size)> {
    let id = |n: u64| Id::new(replica::ids::Scope([0x60; 16]), n).unwrap();
    let mut ring = vec![(id(100), node(), Vec3::ZERO, Size::Standard)];
    for k in 0..14u64 {
        let a = k as f64 * std::f64::consts::TAU / 14.0;
        let p = Vec3::new(
            (a.cos() * 1_300_000.0) as i64,
            0,
            (a.sin() * 1_300_000.0) as i64,
        );
        ring.push((id(101 + k), node(), p, Size::Standard));
    }
    ring
}

fn ask_6040(from: Vec3) -> Ask {
    let id = |n| Id::new(replica::ids::Scope([0x60; 16]), n).unwrap();
    Ask {
        who: id(1),
        order: id(2),
        node: node(),
        from,
        target: target(0),
        carried: false,
    }
}

/// #6040: a place bodies at rest have walled in is not granted, whether the asker is near (its straight way in is
/// shut) or far (no way out of the place is open): the asker is granted the nearest place outside the ring. Without
/// the ring it is granted one of ring 1.
#[test]
fn a_place_walled_in_by_bodies_at_rest_is_not_granted() {
    for from in [Vec3::new(-3_000_000, 0, 0), Vec3::new(-12_000_000, 0, 0)] {
        let ask = ask_6040(from);
        let mut spots = Spots::new();
        spots
            .write_sized(&mut Open6040, &[(ask, Size::Standard)], &ring_6040(), 0)
            .unwrap();
        let got = spots.of(ask.who, &ask.target).unwrap().unwrap();
        assert!(flat(got, Vec3::ZERO) > 1_300_000, "{from:?}: {got:?}");
        assert!(
            !way_shut(
                &ring_6040()
                    .iter()
                    .map(|&(id, _, p, s)| (id, p, s))
                    .collect::<Vec<_>>(),
                ask.who,
                Size::Standard,
                from,
                got
            ),
            "{from:?}: its way in is open"
        );
    }
    // With only the body on the target's spot, a place of ring 1.
    let ask = ask_6040(Vec3::new(-3_000_000, 0, 0));
    let mut spots = Spots::new();
    spots
        .write_sized(
            &mut Open6040,
            &[(ask, Size::Standard)],
            &ring_6040()[..1],
            0,
        )
        .unwrap();
    let got = spots.of(ask.who, &ask.target).unwrap().unwrap();
    assert!(flat(got, Vec3::ZERO) < 1_000_000, "{got:?}");
}

/// #7491: a large body sent to a point 717 mm from a medium body at rest (inside its room), from behind that body, the
/// side, beyond the point, and the other side: from each it is granted a place as near the point as from the side and
/// clear of the medium body's room. From behind, every straight way in to such a place crosses the medium body, which
/// alone shuts it: the walk round it is open, and judged so. Before, from behind it was granted a place 1.4 m off.
#[test]
fn a_place_beside_a_body_at_rest_is_granted_from_behind_it_as_from_the_side() {
    let id = |n: u64| Id::new(replica::ids::Scope([0x74; 16]), n).unwrap();
    let keeper = Vec3::new(-717_000, 0, 0);
    let rest = [(id(100), node(), keeper, Size::Medium)];
    let room = Size::Large.room_mm(Size::Medium) * 1000;
    let mut near = Vec::new();
    for (side, from) in [
        ("behind", Vec3::new(-4_217_000, 0, 0)),
        ("north", Vec3::new(-717_000, 0, -3_500_000)),
        ("beyond", Vec3::new(2_783_000, 0, 0)),
        ("south", Vec3::new(-717_000, 0, 3_500_000)),
    ] {
        let ask = Ask {
            who: id(1),
            order: id(2),
            node: node(),
            from,
            target: target(0),
            carried: false,
        };
        let mut spots = Spots::new();
        spots
            .write_sized(&mut Open6040, &[(ask, Size::Large)], &rest, 0)
            .unwrap();
        let got = spots.of(ask.who, &ask.target).unwrap().unwrap();
        println!(
            "{side}: granted {got:?}, {} mm off",
            flat(got, Vec3::ZERO) / 1000
        );
        assert!(
            flat(got, keeper) >= room,
            "{side}: clear of the keeper: {got:?}"
        );
        near.push(flat(got, Vec3::ZERO));
    }
    assert!(
        near.iter().all(|&d| d <= 700_000),
        "from every side as near as from the side: {near:?}"
    );
}

/// #7491: the walk round is judged on ground and only round the body that keeps the point. A large asker behind a
/// medium body that keeps the point (its room takes the point in): on open ground the way round is open. In a corridor
/// 1.6 m wide (walls 0.8 m either side of the body's line) every way round passes the walls, so it is shut, as the
/// straight rule had it. And a body that alone shuts the straight line but stands 2.5 m short of the point, keeping it
/// from no one, is not walked round: the way stays shut.
#[test]
fn a_walk_round_is_kept_to_ground_and_to_the_body_that_keeps_the_point() {
    let id = |n: u64| Id::new(replica::ids::Scope([0x74; 16]), n).unwrap();
    let point = Vec3::ZERO;
    let from = Vec3::new(-4_217_000, 0, 0);
    let place = Vec3::new(606_218, 0, 350_000);
    let keeper = [(id(100), Vec3::new(-717_000, 0, 0), Size::Medium)];
    let open = |_: Vec3| true;
    let corridor = |p: Vec3| p.z.abs() <= 800_000;
    assert!(
        way_shut(&keeper, id(1), Size::Large, from, place),
        "the straight way is shut"
    );
    assert!(
        !way_in_shut(&keeper, id(1), Size::Large, from, place, &open, Some(point)),
        "open ground: the way round the keeper is open"
    );
    assert!(
        corridor(place) && corridor(from),
        "both ends stand in the corridor"
    );
    assert!(
        way_in_shut(
            &keeper,
            id(1),
            Size::Large,
            from,
            place,
            &corridor,
            Some(point)
        ),
        "walls beside the keeper: no way round"
    );
    let short = [(id(101), Vec3::new(-2_500_000, 0, 0), Size::Medium)];
    let past = Vec3::new(606_218, 0, 0);
    assert!(
        way_shut(&short, id(1), Size::Large, from, past),
        "it alone shuts the line"
    );
    assert!(
        way_in_shut(&short, id(1), Size::Large, from, past, &open, Some(point)),
        "a body that keeps no point is not walked round"
    );
}

/// #10188: open ground round a desk 1.4 by 0.7 m whose middle is the target: no standard body stands within its radius
/// of the desk, nor within it of a wall (half sizes, x and z) round a middle.
struct RoundADesk(Vec<(Vec3, [i64; 2])>);
impl ClassGround for RoundADesk {
    fn stand(&self, _: Size, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let in_wall = |&(w, [x, z]): &(Vec3, [i64; 2])| {
            (p.x - w.x).abs() < x + 280_000 && (p.z - w.z).abs() < z + 280_000
        };
        (p.y == 0 && (p.x.abs() >= 980_000 || p.z.abs() >= 630_000) && !self.0.iter().any(in_wall))
            .then_some((p, p))
    }
    fn passage(&self, _: Size, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Size, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
}

/// #10188: an asker 4.2 m from a desk with another body at rest right beside it, on the desk's side: the body alone
/// shuts the straight way to every place by the desk. The way round it is open, so the asker is granted a place by the
/// desk, as it is with nobody there (before, one beside its own feet). With a second body beside the first, neither
/// alone shuts the way: it is not walked round, as in any crowd. A body is beside the asker up to 1.28 m off, a pitch
/// past both bodies' room: one farther on the line shuts the places behind it, as before. With a wall on one side of
/// the body the way round is by the other; with one on each side there is none.
#[test]
fn a_body_beside_the_asker_keeps_no_place_by_a_desk_from_it() {
    let id = |n: u64| Id::new(replica::ids::Scope([0x60; 16]), n).unwrap();
    let ask = ask_6040(Vec3::new(2_259_000, 0, 3_572_000));
    let among = |rest: &[(i64, i64)], walls: &[(Vec3, [i64; 2])]| {
        let rest: Vec<_> = (100..)
            .zip(rest)
            .map(|(n, &(x, z))| (id(n), node(), Vec3::new(x, 0, z), Size::Standard))
            .collect();
        let mut spots = Spots::new();
        spots
            .write_sized(
                &mut RoundADesk(walls.to_vec()),
                &[(ask, Size::Standard)],
                &rest,
                0,
            )
            .unwrap();
        flat(spots.of(ask.who, &ask.target).unwrap().unwrap(), Vec3::ZERO)
    };
    let granted = |rest: &[(i64, i64)]| among(rest, &[]);
    let alone = granted(&[]);
    let beside = granted(&[(2_000_000, 3_000_000)]);
    println!("{alone} µm from the desk's middle alone, {beside} with a body beside the asker");
    assert!(alone < 1_000_000, "{alone}");
    assert!(
        beside < 1_000_000,
        "as near with a body beside it: {beside}"
    );
    let two = granted(&[(1_700_000, 3_200_000), (2_260_000, 2_950_000)]);
    assert!(two > 1_400_000, "two bodies are not walked round: {two}");
    // Straight ahead on the line to the desk's middle, 1.27 m and 1.29 m from the asker.
    let (near, far) = (
        granted(&[(1_580_000, 2_499_000)]),
        granted(&[(1_569_000, 2_482_000)]),
    );
    println!("1.27 m ahead: {near}, 1.29 m ahead: {far}");
    assert!(near < 1_000_000, "a pitch past both rooms: {near}");
    assert!(far > 1_400_000, "farther than that, as before: {far}");
    // Walls 3 m long across the line, their ends 0.3 m either side of the body's middle: it stands in the gap.
    let wall = |x: i64| (Vec3::new(x, 0, 3_000_000), [1_500_000, 50_000]);
    let (right, left) = (wall(3_800_000), wall(200_000));
    let gap = Vec3::new(2_000_000, 0, 3_000_000);
    let between = RoundADesk(vec![right, left]).stand(Size::Standard, node(), gap);
    assert!(between.is_some(), "a body may stand in the gap");
    let one = among(&[(2_000_000, 3_000_000)], &[right]);
    let both = among(&[(2_000_000, 3_000_000)], &[right, left]);
    println!("a wall on one side: {one}, on both: {both}");
    assert!(one < 1_000_000, "round by the other side: {one}");
    assert!(both > 1_400_000, "no way round: {both}");
}

/// #6040: a walker granted a place of ring 1 before the ring stood round it, and held still on its way for [`STUCK`],
/// lets the place go (`way-shut`, named to the runner) and is granted one it can walk to from where it stands. Held
/// for less, or moving, it keeps its place.
#[test]
fn a_walker_held_with_its_way_in_shut_is_granted_again_from_where_it_stands() {
    let from = Vec3::new(-3_000_000, 0, 0);
    let ask = ask_6040(from);
    let mut spots = Spots::new();
    spots
        .write_sized(
            &mut Open6040,
            &[(ask, Size::Standard)],
            &ring_6040()[..1],
            0,
        )
        .unwrap();
    let held = spots.of(ask.who, &ask.target).unwrap().unwrap();
    assert!(flat(held, Vec3::ZERO) < 1_000_000, "{held:?}");
    // Seen on its way from the first pass after its grant.
    let ring = ring_6040();
    let first = 50_000;
    let mut t = 0;
    while t < first + STUCK {
        t += 50_000;
        spots
            .write_sized(&mut Open6040, &[(ask, Size::Standard)], &ring, t)
            .unwrap();
        if t < first + STUCK {
            assert_eq!(spots.of(ask.who, &ask.target).unwrap().unwrap(), held);
            assert!(spots.revoked().is_empty());
        }
    }
    assert_eq!(spots.revoked(), vec![ask.who]);
    let got = spots.of(ask.who, &ask.target).unwrap().unwrap();
    assert!(flat(got, Vec3::ZERO) > 1_300_000, "{got:?}");
    assert!(spots.record.iter().any(|e| matches!(
        e,
        Entry::Release {
            why: "way-shut",
            ..
        }
    )));
}

/// #6776: a place not walled in, whose straight way from the asker crosses bodies at rest, is not granted however far
/// the asker is: the half of #6040's ring on the asker's side stands between it and the target's places, which are
/// open on the far side. The asker, 12 m off, is granted a place its straight way reaches clear of every body: at the
/// crowd's edge, not through it.
#[test]
fn a_place_whose_way_in_crosses_bodies_at_rest_is_not_granted_from_afar() {
    let from = Vec3::new(-12_000_000, 0, 0);
    let ask = ask_6040(from);
    let crowd: Vec<_> = ring_6040()
        .into_iter()
        .filter(|&(_, _, p, _)| p.x <= 0)
        .collect();
    let rest: Vec<_> = crowd.iter().map(|&(id, _, p, s)| (id, p, s)).collect();
    let mut spots = Spots::new();
    spots
        .write_sized(&mut Open6040, &[(ask, Size::Standard)], &crowd, 0)
        .unwrap();
    let got = spots.of(ask.who, &ask.target).unwrap().unwrap();
    assert!(
        !way_shut(&rest, ask.who, Size::Standard, from, got),
        "its way in is open: {got:?}"
    );
    assert!(
        got.x < 0 && flat(got, Vec3::ZERO) > 1_300_000,
        "at the crowd's edge on the asker's side: {got:?}"
    );
    // The places of ring 1 are free and not walled in: the crowd alone keeps them from this asker.
    let inner = spots
        .table(&ask.target)
        .unwrap()
        .places
        .iter()
        .filter(|p| p.ring == 1)
        .map(|p| p.world)
        .collect::<Vec<_>>();
    assert!(!inner.is_empty() && !inner.contains(&got), "{got:?}");
    assert!(
        inner
            .iter()
            .all(|&p| way_shut(&rest, ask.who, Size::Standard, from, p)),
        "every place of ring 1 lies across the crowd"
    );
}

/// #6776: bodies at rest beside a far asker shut no place: two stand 1 m ahead of it, 12 m from the target, across
/// its straight way to every place. The asker is granted a place of ring 1 as if they were not there (the walk goes
/// round them; the line that far off is not yet the walk).
#[test]
fn bodies_at_rest_beside_a_far_asker_shut_no_place() {
    let from = Vec3::new(-12_000_000, 0, 0);
    let ask = ask_6040(from);
    let id = |n: u64| Id::new(replica::ids::Scope([0x60; 16]), n).unwrap();
    let mut rest = ring_6040()[..1].to_vec();
    for (k, z) in [(0, -300_000), (1, 300_000)] {
        rest.push((
            id(200 + k),
            node(),
            Vec3::new(-11_000_000, 0, z),
            Size::Standard,
        ));
    }
    let mut spots = Spots::new();
    spots
        .write_sized(&mut Open6040, &[(ask, Size::Standard)], &rest, 0)
        .unwrap();
    let got = spots.of(ask.who, &ask.target).unwrap().unwrap();
    assert!(flat(got, Vec3::ZERO) < 1_000_000, "{got:?}");
}

/// Open ground beyond 1 m of the origin, and a pocket within 0.2 m of it that no walk from outside reaches: the ground
/// under a school desk, walled in by its legs and the chairs round it (#4072).
struct Pocket;

impl Pocket {
    fn inner(p: Vec3) -> bool {
        flat(p, Vec3::ZERO) < 200_000
    }
}

impl Ground for Pocket {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        (Pocket::inner(p) || flat(p, Vec3::ZERO) > 1_000_000).then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        (Pocket::inner(a) == Pocket::inner(b)).then(|| flat(a, b))
    }
}

#[test]
fn a_point_in_a_pocket_no_walk_reaches_is_acted_at_from_a_place_within_reach_the_walk_reaches() {
    let mut g = Pocket;
    let t = target(0);
    let from = Vec3::new(5_000_000, 0, 0);
    let p = within(&mut g, t, REACH, Some((node(), from))).expect("a place within reach");
    assert!(!Pocket::inner(p) && g.stand(node(), p).is_some(), "{p:?}");
    assert!(flat(p, t.point()) <= REACH, "within reach: {p:?}");
    assert!(g.walk(node(), from, node(), p).is_some(), "reached: {p:?}");
    // From inside the pocket, and with no asker, the point is its own place, as before.
    let inside = Some((node(), Vec3::new(100_000, 0, 0)));
    assert_eq!(within(&mut g, t, REACH, inside), Some(t.point()));
    assert_eq!(within(&mut g, t, REACH, None), Some(t.point()));
}

#[test]
fn a_walker_sent_to_a_point_in_a_pocket_is_granted_the_nearest_place_beside_it() {
    let id = |n| Id::new(replica::ids::Scope([0x66; 16]), n).unwrap();
    let ask = |n, x| Ask {
        who: id(n),
        order: id(n + 100),
        node: node(),
        from: Vec3::new(x, 0, 0),
        target: target(0),
        carried: false,
    };
    let (a, b) = (ask(1, 5_000_000), ask(2, -5_000_000));
    let mut spots = Spots::new();
    spots.write(&mut Pocket, &[a, b], 0).unwrap();
    for w in [a, b] {
        let p = spots
            .of(w.who, &w.target)
            .expect("an answer")
            .expect("a place, not spot-none-free");
        assert!(!Pocket::inner(p), "outside the pocket: {p:?}");
        assert!(Pocket.walk(node(), w.from, node(), p).is_some());
        assert_eq!(
            p.x.signum(),
            w.from.x.signum(),
            "on the walker's side: {p:?}"
        );
        assert!(flat(p, Vec3::ZERO) <= 2 * PITCH, "beside the point: {p:?}");
    }
}

/// #2803: tables that keep no record (a served world's, [`Spots::forget_record`]) grant, refuse and release exactly
/// as tables that keep one, and hold no entry however many passes are written.
#[test]
fn tables_that_keep_no_record_answer_the_same_and_hold_no_entry() {
    let id = |n| Id::new(replica::ids::Scope([0x67; 16]), n).unwrap();
    let ask = |n: u64, x, t| Ask {
        who: id(n),
        order: id(n + 100),
        node: node(),
        from: Vec3::new(x, 0, 0),
        target: target(t),
        carried: false,
    };
    let (mut kept, mut bare) = (Spots::new(), Spots::new());
    // Forgotten after a first pass: what was kept until then is dropped too.
    let first = [ask(1, 5_000_000, 0), ask(2, -5_000_000, 0)];
    kept.write(&mut Pocket, &first, 0).unwrap();
    bare.write(&mut Pocket, &first, 0).unwrap();
    assert_eq!(bare.record, kept.record);
    assert!(!bare.record.is_empty());
    bare.forget_record();
    assert!(bare.record.is_empty());
    for pass in 1..200i64 {
        // Each pass, each walker asks for the target it did not ask for last: a release and a grant each.
        let (t1, t2) = ((pass % 2) * 20_000_000, ((pass + 1) % 2) * 20_000_000);
        let asks = [ask(1, 5_000_000, t1), ask(2, -5_000_000, t2)];
        kept.write(&mut Pocket, &asks, pass).unwrap();
        bare.write(&mut Pocket, &asks, pass).unwrap();
        for a in asks {
            let place = kept.of(a.who, &a.target);
            assert!(place.is_some(), "an answer");
            assert_eq!(bare.of(a.who, &a.target), place, "the same answer");
        }
    }
    assert!(
        kept.record.len() >= 400,
        "the record grows with every pass: {}",
        kept.record.len()
    );
    assert!(bare.record.is_empty(), "a record not kept holds no entry");
}

/// Standable everywhere, but an island within 8 m of the origin no walk from outside reaches (a floor with no way up),
/// counting the walks that find no way: each would be a route search over the asker's whole part. With `knows`, it
/// tells a place cut off without a walk ([`Ground::may_reach`], as the town's map parts do).
struct Island {
    knows: bool,
    misses: usize,
}

fn on_island(p: Vec3) -> bool {
    flat(p, Vec3::ZERO) < 8_000_000
}

impl Ground for Island {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        Some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        let w = (on_island(a) == on_island(b)).then(|| flat(a, b));
        self.misses += usize::from(w.is_none());
        w
    }
    fn may_reach(&self, _: Id, a: Vec3, _: Id, b: Vec3) -> bool {
        !self.knows || on_island(a) == on_island(b)
    }
}

/// #4072's review: a standable target the asker's walk does not reach costs a bounded number of failed walks, not one
/// per place round it (about 570 within reach, 345 in a table): none past the first when the ground can tell, at most
/// [`MISSES_MOST`] per pass when it cannot. It answers as before: the point itself for a form's walk,
/// `spot-none-free` for a plain one.
#[test]
fn a_target_cut_off_from_the_asker_answers_after_a_bounded_number_of_walks() {
    let from = Vec3::new(20_000_000, 0, 0);
    let t = target(0);
    let id = |n| Id::new(replica::ids::Scope([0x67; 16]), n).unwrap();
    for (knows, most_within, most_grant) in
        [(false, MISSES_MOST + 1, 2 * MISSES_MOST + 1), (true, 1, 1)]
    {
        let mut g = Island { knows, misses: 0 };
        assert_eq!(
            within(&mut g, t, REACH, Some((node(), from))),
            Some(t.point())
        );
        assert!(
            g.misses <= most_within,
            "within ({knows}): {} walks found no way",
            g.misses
        );
        let mut g = Island { knows, misses: 0 };
        let ask = Ask {
            who: id(1),
            order: id(2),
            node: node(),
            from,
            target: t,
            carried: false,
        };
        let mut spots = Spots::new();
        spots.write(&mut g, &[ask], 0).unwrap();
        assert_eq!(spots.of(ask.who, &t), Some(Err("spot-none-free")));
        assert!(
            g.misses <= most_grant,
            "a grant ({knows}): {} walks found no way",
            g.misses
        );
    }
}

/// #4171: a walk sent while the world carries its body across a link (part way up a stair, on no floor's ground) is
/// not refused `spot-none-free` with every place free: its ask waits, unanswered, and is granted once the body has
/// landed. An asker off the ground and not carried is refused as before.
#[test]
fn an_ask_from_a_body_mid_crossing_waits_for_its_landing() {
    let mut g = Block { half: 1_000_000 };
    let id = |n| Id::new(replica::ids::Scope([0x68; 16]), n).unwrap();
    let t = target(5_000_000);
    let mid_stair = Vec3::new(0, 400_000, 0);
    let ask = |carried, from| Ask {
        who: id(1),
        order: id(2),
        node: node(),
        from,
        target: t,
        carried,
    };
    let mut spots = Spots::new();
    for tick in 0..3 {
        spots.write(&mut g, &[ask(true, mid_stair)], tick).unwrap();
        assert_eq!(spots.of(id(1), &t), None, "no answer while carried");
    }
    let landed = Vec3::new(2_000_000, 0, 0);
    spots.write(&mut g, &[ask(false, landed)], 3).unwrap();
    assert_eq!(
        spots.of(id(1), &t),
        Some(Ok(t.point())),
        "landed, it is granted the point"
    );
    let mut spots = Spots::new();
    spots.write(&mut g, &[ask(false, mid_stair)], 0).unwrap();
    assert_eq!(spots.of(id(1), &t), Some(Err("spot-none-free")));
}

/// [`Block`] whose start, as the town's (`Map::spot_near` within the walk's 20 mm), is the block's nearest edge for a
/// point no more than 20 mm inside it; and a walk only from where a body stands.
struct Edged(Block);

impl Ground for Edged {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, n: Id, a: Vec3, m: Id, b: Vec3) -> Option<i64> {
        self.stand(n, a)?;
        self.0.walk(n, a, m, b)
    }
    fn start(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.stand(n, p).or_else(|| {
            let h = self.0.half;
            (p.x.abs() <= h && p.z.abs() <= h && h - p.x.abs() <= 20_000).then(|| {
                let q = Vec3::new(p.x.signum() * (h + 1), p.y, p.z);
                (q, q)
            })
        })
    }
}

/// The 0.137 trial: a body pressed on a stump's edge, its centre a hair inside the stump's cut, was refused every walk
/// `spot-none-free` (where it stood is no standing point), though its walk leaves from the edge beside it. Its ask
/// now leaves from there and is granted; a body further in is refused as before.
#[test]
fn an_asker_a_hair_off_the_ground_leaves_from_the_edge_beside_it() {
    let mut g = Edged(Block { half: 1_000_000 });
    let id = |n| Id::new(replica::ids::Scope([0x69; 16]), n).unwrap();
    let t = target(5_000_000);
    let ask = |from| Ask {
        who: id(1),
        order: id(2),
        node: node(),
        from,
        target: t,
        carried: false,
    };
    let pressed = Vec3::new(999_500, 0, 0);
    assert!(g.stand(node(), pressed).is_none(), "not a standing point");
    let mut spots = Spots::new();
    spots.write(&mut g, &[ask(pressed)], 0).unwrap();
    assert_eq!(spots.of(id(1), &t), Some(Ok(t.point())), "granted");
    let inside = Vec3::new(500_000, 0, 0);
    let mut spots = Spots::new();
    spots.write(&mut g, &[ask(inside)], 0).unwrap();
    assert_eq!(spots.of(id(1), &t), Some(Err("spot-none-free")));
}

/// A 4 m bench (#4072 follow-up) against a wall: no standing behind it (z below -0.6 m), on it or within 0.2 m of it
/// (|x| up to 2.2 m, |z| up to 0.6 m), nor in front of its middle, where a row of stools stands (|x| below 1.5 m, z
/// up to 2 m). Every walk is straight.
struct Bench;

impl Ground for Bench {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let behind = p.z < -600_000;
        let on = p.x.abs() <= 2_200_000 && p.z.abs() <= 600_000;
        let stools = p.x.abs() < 1_500_000 && p.z <= 2_000_000;
        (!behind && !on && !stools).then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
}

/// The footprint of a box `x` by `z` µm round the origin.
fn box_ring(x: i64, z: i64) -> [Vec3; 4] {
    let c = |u: i64, v: i64| Vec3::new(u, 0, v);
    [c(-x, -z), c(x, -z), c(x, z), c(-x, z)]
}

#[test]
fn a_long_thing_whose_middle_is_out_of_reach_is_acted_at_from_beside_its_outline() {
    let mut g = Bench;
    let ring = box_ring(2_000_000, 400_000);
    let t = target(0);
    for side in [1, -1] {
        let from = Some((node(), Vec3::new(side * 8_000_000, 0, 3_000_000)));
        // By its middle, nothing is within reach: the stools stand before it and the wall behind it.
        assert_eq!(within(&mut g, t, REACH, from), None);
        let p =
            within_footprint(&mut g, t, &ring, false, REACH, from).expect("a place by its outline");
        assert!(g.stand(node(), p).is_some(), "a body stands there: {p:?}");
        assert!(
            to_outline(p, &ring) <= 400_000,
            "close by the outline: {p:?}"
        );
        assert!(p.x * side >= 1_500_000, "at the asker's end: {p:?}");
        assert_eq!(
            within_footprint(&mut g, t, &ring, false, REACH, from),
            Some(p),
            "the same every time"
        );
    }
}

#[test]
fn a_thing_is_acted_at_from_the_place_by_its_outline_on_the_askers_side() {
    let mut g = Block { half: 1_000_000 };
    let ring = box_ring(1_000_000, 1_000_000);
    for side in [1, -1] {
        let from = Some((node(), Vec3::new(side * 5_000_000, 0, 0)));
        let p = within_footprint(&mut g, target(0), &ring, false, REACH, from).expect("a place");
        assert!(p.x * side > 1_000_000, "on the asker's side: {p:?}");
        assert_eq!(
            to_outline(p, &ring),
            REACH_PITCH,
            "a pitch out from it: {p:?}"
        );
    }
    // With no asker, by the gap alone: a place a pitch out from the outline.
    let p = within_footprint(&mut g, target(0), &ring, false, REACH, None).expect("a place");
    assert_eq!(to_outline(p, &ring), REACH_PITCH, "{p:?}");
}

#[test]
fn a_thing_with_no_place_within_reach_of_its_outline_has_none() {
    let mut g = Block { half: 1_400_000 };
    let ring = box_ring(50_000, 50_000);
    let from = Some((node(), Vec3::new(5_000_000, 0, 0)));
    assert_eq!(
        within_footprint(&mut g, target(0), &ring, false, REACH, from),
        None
    );
    assert_eq!(
        within_footprint(&mut g, target(0), &ring, false, REACH, None),
        None
    );
}

#[test]
fn a_footprint_is_the_box_of_its_entrys_bounds_round_its_origin() {
    let entry = replica::rules::json::parse(r#"{"geometry": {"bounds_mm": [1770, 1500, 795]}}"#)
        .expect("json");
    let (corners, height) = footprint(&entry).expect("a footprint");
    assert_eq!(corners, box_ring(885_000, 397_500));
    assert_eq!(height, 1_500_000);
    let none = replica::rules::json::parse(r#"{"geometry": {}}"#).expect("json");
    assert_eq!(footprint(&none), None);
    // Inside the outline is no gap; outside, the gap to its nearest edge or corner.
    let ring = box_ring(1_000_000, 500_000);
    assert_eq!(to_outline(Vec3::new(300_000, 0, -200_000), &ring), 0);
    assert_eq!(to_outline(Vec3::new(1_300_000, 0, 0), &ring), 300_000);
    assert_eq!(to_outline(Vec3::new(1_300_000, 0, 900_000), &ring), 500_000);
}

#[test]
fn a_walk_to_be_at_a_walkable_thing_ends_on_it_near_the_asker_and_others_beside_it() {
    // Open ground everywhere: a rug 3 m by 2 m round the origin, the asker 5 m east.
    let mut g = Block { half: -1 };
    let ring = box_ring(1_500_000, 1_000_000);
    let from = Some((node(), Vec3::new(5_000_000, 0, 0)));
    let on = within_footprint(&mut g, target(0), &ring, true, REACH, from).expect("on it");
    assert_eq!(to_outline(on, &ring), 0, "inside its outline: {on:?}");
    let depth = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| to_segment(on, *a, *b))
        .min()
        .unwrap();
    assert!(depth >= ON_DEPTH, "a body's width in from its edge: {on:?}");
    assert!(on.x > 0, "on the asker's side: {on:?}");
    // Not walkable: by its near edge, not on it.
    let by = within_footprint(&mut g, target(0), &ring, false, REACH, from).expect("by it");
    assert_eq!(by.x, 1_500_000, "on its east edge: {by:?}");
}

/// Open ground that counts the places it is asked about.
struct Counting(std::cell::Cell<u64>);

impl Ground for Counting {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.set(self.0.get() + 1);
        Some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
}

#[test]
fn the_places_tried_round_an_outline_do_not_grow_with_its_size() {
    let bands = REACH / REACH_PITCH + 1;
    for half in [400_000, 18_000_000, 100_000_000] {
        for on in [false, true] {
            let mut g = Counting(std::cell::Cell::new(0));
            let ring = box_ring(half, half / 2);
            let from = Some((node(), Vec3::new(half + 5_000_000, 0, 0)));
            let p = within_footprint(&mut g, target(0), &ring, on, REACH, from).expect("a place");
            // The asker's own place, then at most a band's places (and one per edge for the ends) on each band.
            let most = 1 + 2 * bands * (BAND_PLACES + 4);
            assert!(
                g.0.get() <= most as u64,
                "{half} µm: {} places tried",
                g.0.get()
            );
            assert!(p.x > 0, "on the asker's side: {p:?}");
        }
    }
}

#[test]
fn a_thing_is_walkable_when_a_place_a_floor_to_stand_on_a_step_high_or_stood_on_inside() {
    let j = |t: &str| replica::rules::json::parse(t).expect("json");
    assert!(walkable(&j(r#"{"owner": "place"}"#)), "a deck");
    // A mat: no taller than a step.
    assert!(
        walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [3000, 20, 2000]}}"#
        )),
        "a mat"
    );
    // A dance floor's area allows standing.
    assert!(
        walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [4000, 400, 4000]},
                "areas": {"top": {"allows": {"stand": "on"}}}}"#
        )),
        "an area to stand on"
    );
    // A stage: its spots stand inside its outline.
    assert!(
        walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [8040, 4940, 5640]},
                "slots": {"spot_1": {"admits": "body", "at_mm": [-3150, 940, 1800]}}}"#
        )),
        "a stage"
    );
    // A bed: its mattress allows lying and sitting only, and it is taller than a step.
    assert!(
        !walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [1000, 600, 2100]},
                "areas": {"mattress": {"allows": {"lie": "on", "sit": "edge"}}}}"#
        )),
        "a bed"
    );
    // A pool table: its players' standing slots lie outside its outline.
    assert!(
        !walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [2700, 800, 1500]},
                "slots": {"player_1": {"admits": "body", "at_mm": [0, 0, 1200]}}}"#
        )),
        "a pool table"
    );
    assert!(
        !walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [600, 900, 600]},
                "slots": {"rest": {"admits": "body", "posture": "sit", "at_mm": [0, 450, 0]}}}"#
        )),
        "a chair"
    );
    assert!(
        !walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [1770, 1500, 795]}}"#
        )),
        "a workbench"
    );
    assert!(
        !walkable(&j(
            r#"{"owner": "thing", "geometry": {"bounds_mm": [200, 80, 200]}}"#
        )),
        "a bowl"
    );
}

/// 0.133 A2-5: a thing's deck (node 1) with room for one body at its middle, on open ground (node 2) where none
/// stands within 1 m of the middle (under the deck), or, `bare`, within 16 m of it, nor within 0.3 m of `hole`.
/// Walks are straight, except: with `river`, none crosses x = 10 m; with `wall`, one that crosses x = 3 m goes 40 m
/// round.
#[derive(Default)]
struct Deck {
    bare: bool,
    river: bool,
    wall: bool,
    hole: Option<Vec3>,
}

fn deck() -> Id {
    Id::new(replica::ids::Scope([0xa5; 16]), 1).expect("an id")
}

fn open_ground() -> Id {
    Id::new(replica::ids::Scope([0xa5; 16]), 2).expect("an id")
}

impl Ground for Deck {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let r = flat(p, Vec3::ZERO);
        let ok = if n == deck() {
            r < 400_000
        } else {
            r > if self.bare { 16_000_000 } else { 1_000_000 }
                && self.hole.is_none_or(|h| flat(h, p) > 300_000)
        };
        ok.then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        let across = |x: i64| (a.x > x) != (b.x > x);
        if self.river && across(10_000_000) {
            return None;
        }
        Some(
            flat(a, b)
                + if self.wall && across(3_000_000) {
                    40_000_000
                } else {
                    0
                },
        )
    }
    fn overflow_at(&self, n: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        if n == deck() {
            vec![(open_ground(), p)]
        } else {
            Vec::new()
        }
    }
}

/// The tables' passes over `asks` from `at` until each is answered: a burst of overflow asks is answered at most
/// `OVERFLOW_EACH` a pass.
fn passes(spots: &mut Spots, g: &mut Deck, asks: &[Ask], at: Micros) {
    for k in 0..20 {
        spots.write(g, asks, at + k).unwrap();
        if asks
            .iter()
            .all(|a| spots.granted(a.who, &a.target).is_some())
        {
            return;
        }
    }
    panic!("not every ask answered in 20 passes");
}

fn granted_all(spots: &Spots, asks: &[Ask]) -> Vec<Option<Granted>> {
    asks.iter()
        .map(|a| spots.granted(a.who, &a.target).and_then(Result::ok))
        .collect()
}

fn deck_asks(n: u64) -> Vec<Ask> {
    let id = |k| Id::new(replica::ids::Scope([0xa6; 16]), k).unwrap();
    (0..n)
        .map(|k| Ask {
            who: id(1 + k),
            order: id(100 + k),
            node: open_ground(),
            from: Vec3::new(20_000_000, 0, k as i64 * 1_000_000),
            target: Target::new(deck(), Vec3::ZERO),
            carried: false,
        })
        .collect()
}

/// A2-5: the deck's one place held, the others sent to it are granted overflow points on the open ground round it,
/// nearest first, each its own and a body's room apart; released like any place when their orders end.
#[test]
fn a2_5_a_full_place_overflows_onto_the_ground_round_it() {
    let mut g = Deck::default();
    let asks = deck_asks(8);
    let mut spots = Spots::new();
    // One pass answers the deck's own place and at most OVERFLOW_EACH overflow points; the rest wait, unrefused.
    spots.write(&mut g, &asks, 0).unwrap();
    let first = asks
        .iter()
        .filter(|a| spots.granted(a.who, &a.target).is_some())
        .count();
    assert_eq!(first, 1 + OVERFLOW_EACH, "a burst spread over passes");
    assert!(
        asks.iter()
            .all(|a| !matches!(spots.granted(a.who, &a.target), Some(Err(_))))
    );
    passes(&mut spots, &mut g, &asks, 1);
    let got: Vec<Granted> = asks
        .iter()
        .map(|a| {
            spots
                .granted(a.who, &a.target)
                .expect("answered")
                .expect("granted")
        })
        .collect();
    println!("A2-5 overflow: {got:?}");
    assert_eq!(
        (got[0].node, got[0].at, got[0].overflow),
        (deck(), Vec3::ZERO, false),
        "the first on the deck"
    );
    for (i, g) in got.iter().enumerate().skip(1) {
        assert!(
            g.overflow && g.node == open_ground(),
            "an overflow point: {g:?}"
        );
        let r = flat(g.at, Vec3::ZERO);
        assert!(
            r > 1_000_000 && r <= 3 * PITCH + 1,
            "nearest first, round the deck: {r} µm"
        );
        for h in &got[..i] {
            assert!(
                flat(g.at, h.at) >= 690_000,
                "a body's room apart: {g:?} {h:?}"
            );
        }
    }
    // Their orders end: every place is released.
    spots.write(&mut g, &[], 1).unwrap();
    let released = spots
        .record
        .iter()
        .filter(|e| {
            matches!(
                e,
                Entry::Release {
                    why: "order-ended",
                    ..
                }
            )
        })
        .count();
    assert_eq!(released, 8, "all released");
    assert!(spots.held.is_empty());
}

/// A2-5: with no standing point on the ground within `OVERFLOW` of the place, the overflow is refused, `spot-none-free`.
#[test]
fn a2_5_no_ground_round_a_full_place_is_refused() {
    let mut g = Deck {
        bare: true,
        ..Deck::default()
    };
    let asks = deck_asks(2);
    let mut spots = Spots::new();
    passes(&mut spots, &mut g, &asks, 0);
    assert!(matches!(
        spots.granted(asks[0].who, &asks[0].target),
        Some(Ok(_))
    ));
    assert_eq!(
        spots.granted(asks[1].who, &asks[1].target),
        Some(Err("spot-none-free"))
    );
}

/// A2-5 (review of #4399): a target the asker cannot reach at all is no crowd: refused `spot-none-free`, never granted
/// an overflow point on its own side of the river.
#[test]
fn a2_5_an_unreachable_place_does_not_overflow() {
    let mut g = Deck {
        river: true,
        ..Deck::default()
    };
    let asks = deck_asks(1);
    let mut spots = Spots::new();
    passes(&mut spots, &mut g, &asks, 0);
    assert_eq!(
        spots.granted(asks[0].who, &asks[0].target),
        Some(Err("spot-none-free"))
    );
}

/// A2-5 (review of #4399): an overflow point is joined on foot to the place. With a wall at x = 3 m between the deck
/// and the askers (who come round it), no point beyond the wall is granted, though the walk to one is shortest.
#[test]
fn a2_5_no_overflow_point_behind_a_wall() {
    let mut g = Deck {
        wall: true,
        ..Deck::default()
    };
    let asks = deck_asks(30);
    let mut spots = Spots::new();
    passes(&mut spots, &mut g, &asks, 0);
    let got = granted_all(&spots, &asks);
    let over: Vec<Granted> = got
        .iter()
        .flatten()
        .filter(|g| g.overflow)
        .copied()
        .collect();
    println!(
        "A2-5 behind a wall: {} overflow points, x at most {:?}",
        over.len(),
        over.iter().map(|g| g.at.x).max()
    );
    assert_eq!(got.iter().flatten().count(), 30, "all granted");
    assert!(
        over.len() == 29 && over.iter().all(|g| g.at.x < 3_000_000),
        "none behind the wall"
    );
}

/// A2-5 (review of #4399): released on retarget (`spot-left`) like any place; across a change of the ground the
/// holders keep their points, and one whose point the change took away is released, named to the runner, and granted
/// another, never one a body holds.
#[test]
fn a2_5_overflow_points_are_released_on_retarget_and_kept_across_a_ground_change() {
    let mut g = Deck::default();
    let mut asks = deck_asks(8);
    let mut spots = Spots::new();
    passes(&mut spots, &mut g, &asks, 0);
    let before = granted_all(&spots, &asks);
    assert!(before[3].is_some_and(|b| b.overflow));
    // The ground changes under the fourth: its point is a hole now.
    g.hole = Some(before[3].unwrap().at);
    spots.invalidate_geometry();
    passes(&mut spots, &mut g, &asks, 100);
    assert_eq!(
        spots.revoked(),
        vec![asks[3].who],
        "the fourth is named to the runner"
    );
    let after = granted_all(&spots, &asks);
    for k in (0..8).filter(|k| *k != 3) {
        assert_eq!(after[k], before[k], "kept its point: {k}");
    }
    let new = after[3].expect("granted again");
    assert!(new.overflow && new.at != before[3].unwrap().at);
    assert!(
        after.iter().flatten().filter(|g| g.at == new.at).count() == 1,
        "a point no other body holds"
    );
    // A newcomer gets a point of its own too.
    let mut more = deck_asks(9);
    passes(&mut spots, &mut g, &more, 200);
    let all = granted_all(&spots, &more);
    let n = all[8].expect("the newcomer is granted");
    assert!(
        all[..8]
            .iter()
            .flatten()
            .all(|g| flat(g.at, n.at) >= 690_000)
    );
    // The second retargets: its overflow point is released, `spot-left`.
    more[1].target = Target::new(open_ground(), Vec3::new(-30_000_000, 0, 0));
    asks = more;
    spots.write(&mut g, &asks, 3).unwrap();
    assert!(spots.record.iter().any(|e| matches!(
        e,
        Entry::Release { who, why: "spot-left", .. } if *who == asks[1].who
    )));
}

/// A cottage's kitchen west of a doorway (#5003's Eden audit): its table, chairs and counter leave no standing west of
/// x = -1 m. The doorway's passage runs from x = -1 m to 1 m: its mouth on the kitchen's side (x up to -0.3 m), the
/// doorway itself east of that. East of x = 1 m is the living room; with `room`, also a strip of kitchen floor at
/// z from 1.2 m to 1.6 m, clear of the doorway. Every walk is straight.
struct Kitchen {
    room: bool,
}

impl Ground for Kitchen {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let strip = self.room && (1_200_000..=1_600_000).contains(&p.z);
        (p.x > -1_000_000 || strip).then_some((p, p))
    }
    fn passage(&self, _: Id, p: Vec3) -> bool {
        p.x > -1_000_000 && p.x < 1_000_000
    }
    fn mouth(&self, n: Id, p: Vec3) -> bool {
        self.passage(n, p) && p.x <= -300_000
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
}

#[test]
fn a_thing_whose_room_has_floor_only_by_its_doorway_is_acted_at_from_the_doorways_mouth() {
    let mut g = Kitchen { room: false };
    // A bowl on the table, 1.2 m west of the doorway's mouth.
    let t = target(-1_500_000);
    let ring = box_ring(150_000, 150_000).map(|c| Vec3::new(c.x - 1_500_000, 0, c.z));
    let from = Some((node(), Vec3::new(5_000_000, 0, 0)));
    for p in [
        within_footprint(&mut g, t, &ring, false, REACH, from).expect("a place by the outline"),
        within(&mut g, t, REACH, from).expect("a place by the middle"),
    ] {
        assert!(g.mouth(node(), p), "at the doorway's mouth: {p:?}");
        assert!(p.x <= -300_000, "never in the doorway itself: {p:?}");
        assert!(to_outline(p, &ring) <= REACH, "within reach: {p:?}");
    }
    // A mouth is a walker's only: with no asker, by the gap alone, none.
    assert_eq!(within_footprint(&mut g, t, &ring, false, REACH, None), None);
    assert_eq!(within(&mut g, t, REACH, None), None);
    // Floor clear of the doorway within reach is taken first, though the mouth is nearer the asker.
    let mut g = Kitchen { room: true };
    let p = within_footprint(&mut g, t, &ring, false, REACH, from).expect("a place");
    assert!(!g.passage(node(), p), "clear of the doorway: {p:?}");
    // The spot tables give no mouth while there is a place: a plain walk there is granted one clear of every passage.
    let mut g = Kitchen { room: false };
    let mut spots = Spots::new();
    let ask = Ask {
        who: node(),
        order: node(),
        node: node(),
        from: Vec3::new(5_000_000, 0, 0),
        target: t,
        carried: false,
    };
    spots.write(&mut g, &[ask], 0).unwrap();
    let granted = spots.of(node(), &t).expect("answered").expect("granted");
    assert!(!g.passage(node(), granted), "{granted:?}");
}

/// A room 8 m by 4 m round the origin, floor to stand on only in the strips `free` (x and z, least and most, µm), of which
/// those nearer its west end than a metre are a doorway's mouth. Out of the room all else is open ground, or none.
struct Full {
    free: Vec<[i64; 4]>,
    open: bool,
    /// Whether nobody can walk anywhere.
    cut_off: bool,
}

const IN: [i64; 2] = [4_000_000, 2_000_000];

impl Ground for Full {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let free = |r: &[i64; 4]| p.x >= r[0] && p.z >= r[1] && p.x <= r[2] && p.z <= r[3];
        (self.open && self.room(node(), p).is_none() || self.free.iter().any(free))
            .then_some((p, p))
    }
    fn passage(&self, _: Id, p: Vec3) -> bool {
        self.room(node(), p).is_some() && p.x < 1_000_000 - IN[0]
    }
    fn mouth(&self, n: Id, p: Vec3) -> bool {
        self.passage(n, p)
    }
    fn walls(&self, _: Id, _: Vec3, _: i64) -> Vec<[[i64; 2]; 4]> {
        // The room's own, and a cupboard in it between its middle and its east end.
        let wall = |x: i64, z: i64, hx: i64, hz: i64| box_ring(hx, hz).map(|p| [p.x + x, p.z + z]);
        vec![
            wall(2_000_000, 0, 100_000, 1_000_000),
            wall(0, IN[1] + 50_000, IN[0], 50_000),
            wall(0, -IN[1] - 50_000, IN[0], 50_000),
            wall(IN[0] + 50_000, 0, 50_000, IN[1]),
            wall(-IN[0] - 50_000, 0, 50_000, IN[1]),
        ]
    }
    fn room(&self, _: Id, p: Vec3) -> Option<Id> {
        (p.x.abs() <= IN[0] && p.z.abs() <= IN[1]).then(node)
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        (!self.cut_off).then(|| flat(a, b))
    }
}

/// #12085: a room's only free floor is a strip 0.1 m wide at its end, behind a cupboard; then one by its doorway alone. A
/// walk to its middle ends there, by the doorway only where there is no other; with neither, none is in the room.
#[test]
fn a_room_is_entered_where_a_body_can_stand_in_it_at_all() {
    let (east, mouth) = (
        [3_450_000, -300_000, 3_550_000, 300_000],
        [-3_550_000, -300_000, -3_450_000, 300_000],
    );
    let sent = |free: &[[i64; 4]], many: u64| {
        let mut g = Full {
            free: free.to_vec(),
            open: true,
            cut_off: false,
        };
        let mut spots = Spots::new();
        let id = |n| Id::new(replica::ids::Scope([0x85; 16]), n).unwrap();
        let asks: Vec<Ask> = (1..=many)
            .map(|n| Ask {
                who: id(n),
                order: id(n + 100),
                node: node(),
                from: Vec3::new(-9_000_000, 0, 0),
                target: target(0),
                carried: false,
            })
            .collect();
        for _ in 0..many {
            spots.write(&mut g, &asks, 0).unwrap();
        }
        let got = asks.iter().map(|a| spots.granted(a.who, &target(0)));
        let got: Vec<_> = got.map(|a| a.expect("answered")).collect();
        println!("#12085 {many} into {free:?}: {got:?}");
        got
    };
    let one = |free: &[[i64; 4]]| sent(free, 1).remove(0).expect("granted");
    let inside = |p: Vec3| p.x.abs() <= IN[0] && p.z.abs() <= IN[1];
    for free in [&[east][..], &[mouth, east]] {
        let p = one(free);
        assert!(inside(p.at) && p.at.x > 0 && !p.behind, "{p:?}");
    }
    let p = one(&[mouth]);
    assert!(inside(p.at) && !p.behind, "{p:?}");
    let p = one(&[]);
    assert!(!inside(p.at) && p.behind, "no arrival: {p:?}");
    // The strip, 0.6 m long, takes one, and one of 1.4 m two, a body's room apart. Whoever finds no room there is told that
    // no place is free, and does not stop in the doorway.
    let long = [3_450_000, -700_000, 3_550_000, 700_000];
    for (strip, takes) in [(east, 1), (long, 2)] {
        let all = sent(&[mouth, strip], 3);
        let at_the_end = |p: &Granted| inside(p.at) && p.at.x > 0 && !p.behind;
        let in_it = all.iter().flatten().filter(|p| at_the_end(p)).count();
        assert_eq!(in_it, takes, "{all:?}");
        let told: Vec<_> = all.iter().filter_map(|a| a.as_ref().err()).collect();
        assert_eq!(told, vec![&"spot-none-free"; 3 - takes], "{all:?}");
    }
}

/// world-memory-growth: Souls walking about for ten minutes of world time keep only the tables of the last minute and
/// the ones held, not one for every target ever asked; and every answer is the one a world that rebuilds every table at
/// every pass gives: a target asked again after its table was dropped, and a table held across every sweep that a
/// newcomer joins later.
#[test]
fn the_tables_no_one_holds_are_dropped_and_answers_stay_the_same() {
    let mut g = Block { half: 1_000_000 };
    let id = |n| Id::new(replica::ids::Scope([0x77; 16]), n).unwrap();
    let (mut spots, mut rebuilt) = (Spots::new(), Spots::new());
    spots.forget_record();
    rebuilt.forget_record();
    let mut most = 0;
    let mut targets = BTreeSet::new();
    let ask = |who: u64, order: u64, x: i64| Ask {
        who: id(who),
        order: id(order),
        node: node(),
        from: Vec3::new(-5_000_000, 0, 0),
        target: target(x),
        carried: false,
    };
    for tick in 0..600i64 {
        let phase = tick / 10;
        // Five walkers, a new target each ten ticks, the same twenty targets again every 200 ticks: two pairs share
        // one, so places are held beside each other.
        let mut asks: Vec<Ask> = (0..5u64)
            .map(|w| {
                let x = 3_000_000 * ((phase % 20) * 3 + w as i64 / 2);
                ask(w + 1, 1_000 + phase as u64 * 10 + w, x)
            })
            .collect();
        // One stays the whole time at a target of its own; another joins it from the fourth minute on.
        asks.push(ask(6, 6, -30_000_000));
        if tick >= 230 {
            asks.push(ask(7, 7, -30_000_000));
        }
        targets.extend(asks.iter().map(|a| a.target.at));
        let at = tick * 1_000_000;
        spots.write(&mut g, &asks, at).unwrap();
        rebuilt.invalidate_geometry();
        rebuilt.write(&mut g, &asks, at).unwrap();
        for a in &asks {
            let got = spots.granted(a.who, &a.target);
            assert!(got.is_some_and(|r| r.is_ok()), "tick {tick}: {got:?}");
            assert_eq!(got, rebuilt.granted(a.who, &a.target), "tick {tick}");
        }
        most = most.max(spots.tables());
    }
    // A minute holds six phases of three targets, the three held at its start and the one held throughout; without the
    // sweep every one of the 61 would be kept.
    assert_eq!(targets.len(), 61);
    assert!(most <= 6 * 3 + 3 + 1, "at most {most} tables");
}

/// #8964: a size class's ground keeps the walk's level rule ([`Ground::walk_ends_on`]): asked through [`Selected`],
/// over a class ground of its own or over a standard body's ground ([`Standard`]), it is the rule's answer, not the
/// default `true`.
#[test]
fn the_walks_level_rule_is_asked_through_a_size_class() {
    let id = |n| Id::new(replica::ids::Scope([0x89; 16]), n).unwrap();
    let (under, open) = (id(1), id(2));
    let from = (id(3), Vec3::new(0, 2_400_000, 0));
    // A point of `under` is walked to on another level; any other on its own node.
    struct Levels(Id);
    impl Ground for Levels {
        fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
            Some((p, p))
        }
        fn passage(&self, _: Id, _: Vec3) -> bool {
            false
        }
        fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
            Some(flat(a, b))
        }
        fn walk_ends_on(&self, _: Id, _: (Id, Vec3), node: Id, _: Vec3) -> bool {
            node != self.0
        }
    }
    impl ClassGround for Levels {
        fn stand(&self, _: Size, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
            Ground::stand(self, n, p)
        }
        fn passage(&self, _: Size, n: Id, p: Vec3) -> bool {
            Ground::passage(self, n, p)
        }
        fn walk(&mut self, _: Size, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
            Ground::walk(self, an, a, bn, b)
        }
        fn walk_ends_on(&self, _: Size, body: Id, from: (Id, Vec3), node: Id, p: Vec3) -> bool {
            Ground::walk_ends_on(self, body, from, node, p)
        }
    }
    let mut own = Levels(under);
    let mut base = Levels(under);
    let mut standard = Standard(&mut base);
    for (what, ground) in [
        ("a class ground", &mut own as &mut dyn ClassGround),
        ("a standard body's ground", &mut standard),
    ] {
        let g = Selected {
            ground,
            size: Size::Standard,
        };
        assert!(
            !g.walk_ends_on(id(4), from, under, Vec3::ZERO),
            "{what}: sent elsewhere"
        );
        assert!(
            g.walk_ends_on(id(4), from, open, Vec3::ZERO),
            "{what}: ends there"
        );
    }
}

/// [`Ground`] `g`, every question passed on but [`Ground::stands_where_asked`]: [`within`]'s rings are all tried, as
/// they were before #8943.
struct EveryRing<'g>(&'g mut dyn Ground);

impl Ground for EveryRing<'_> {
    fn stand(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(node, p)
    }
    fn passage(&self, node: Id, p: Vec3) -> bool {
        self.0.passage(node, p)
    }
    fn in_passage_itself(&self, node: Id, p: Vec3) -> bool {
        self.0.in_passage_itself(node, p)
    }
    fn mouth(&self, node: Id, p: Vec3) -> bool {
        self.0.mouth(node, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.0.walk(an, a, bn, b)
    }
    fn may_reach(&self, an: Id, a: Vec3, bn: Id, b: Vec3) -> bool {
        self.0.may_reach(an, a, bn, b)
    }
    fn overflow_at(&self, node: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        self.0.overflow_at(node, p)
    }
    fn walk_ends_on(&self, body: Id, from: (Id, Vec3), node: Id, p: Vec3) -> bool {
        self.0.walk_ends_on(body, from, node, p)
    }
    fn start(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.start(node, p)
    }
}

/// #9024: with no walker, [`within`] on a walk map's ground stops at the first ring that has a place (#8943), and finds
/// the place it found trying every ring, at a doorway's mouth too ([`within_any`]). That holds because a spot is the
/// point asked to the millimetre ([`Ground::stands_where_asked`]), which is checked first at every point looked at:
/// if a spot ever snaps, this fails before any answer is compared. N2's test world with 24 boxes in its rooms, the
/// hall and the square: the points a body cannot stand on, on a half-metre grid of the open ground and of each
/// building's floors, with ground a body stands on within the reach, up to 300 of each node's. The passage test the views read through the
/// town's index (`View::in_passage`) is the whole test with no boxes (`walk::town::in_passage`) on a metre grid.
#[test]
fn i9024_the_first_ring_stop_finds_the_place_every_ring_finds() {
    use crate::walk::town::{Town, in_passage};
    const M: i64 = 1_000_000;
    const STEP: i64 = 500_000;
    const REACHES: [i64; 2] = [600_000, 1_300_000];
    let w = testworld::generate(1, 24).expect("the test world");
    let im = import_eden::load(&w.text).expect("the world loads");
    let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
    let header = import_eden::header(root, &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let doors = crate::links::Doors::new(header, im.rules, next);
    let mut town = Town::new(im.tree, ground, doors).expect("the town");
    let buildings = town.buildings.clone();
    // Each node's grid: the open ground round the square, the hall, the ring and the building; each building's floors
    // in its own frame, at the height its links' ends give it.
    let mut grids = vec![(ground, 0, -80 * M, 80 * M, -50 * M, 80 * M)];
    for b in &buildings {
        for &floor in b.floors.keys() {
            let ends = b.links.iter().flat_map(|l| l.ends.iter().flatten());
            let y = ends.filter(|e| e.floor == floor).map(|e| e.a.y).next();
            grids.push((floor, y.unwrap_or(0), -30 * M, 30 * M, -30 * M, 30 * M));
        }
    }
    let cells = REACHES[1] / STEP;
    let mut targets: Vec<(Id, Vec3)> = Vec::new();
    town.with_ground(|_, g| {
        // Off the grid too (#9060): each point stood on, moved by an odd number of mm on each axis. A snap to any step
        // of more than a millimetre that divides the grid's 500 mm passes the grid's points but moves these by a
        // millimetre or more.
        const OFF: [i64; 2] = [137_000, 241_000];
        let mut off_grid = 0;
        for &(node, y, x0, x1, z0, z1) in &grids {
            let (nx, nz) = ((x1 - x0) / STEP + 1, (z1 - z0) / STEP + 1);
            let at = |i: i64, j: i64| Vec3::new(x0 + i * STEP, y, z0 + j * STEP);
            let mut stands = vec![false; usize::try_from(nx * nz).unwrap()];
            let cell = |i: i64, j: i64| usize::try_from(i * nz + j).unwrap();
            for i in 0..nx {
                for j in 0..nz {
                    let p = at(i, j);
                    let Some((s, _)) = g.stand(node, p) else {
                        continue;
                    };
                    assert!(
                        (s.x - p.x).abs() < 1_000 && (s.z - p.z).abs() < 1_000,
                        "a spot is the point asked: {s:?} for {p:?} on {node:?}"
                    );
                    stands[cell(i, j)] = true;
                    let q = Vec3::new(p.x + OFF[0], y, p.z + OFF[1]);
                    if let Some((s, _)) = g.stand(node, q) {
                        assert!(
                            (s.x - q.x).abs() < 1_000 && (s.z - q.z).abs() < 1_000,
                            "a spot is the point asked off the grid: {s:?} for {q:?} on {node:?}"
                        );
                        off_grid += 1;
                    }
                }
            }
            let mut near = Vec::new();
            for i in 0..nx {
                for j in 0..nz {
                    let ground_by = |(di, dj): (i64, i64)| {
                        let (a, b) = (i + di, j + dj);
                        (0..nx).contains(&a) && (0..nz).contains(&b) && stands[cell(a, b)]
                    };
                    let round = || (-cells..=cells).any(|di| (-cells..=cells).any(|dj| ground_by((di, dj))));
                    if !stands[cell(i, j)] && round() {
                        near.push((node, at(i, j)));
                    }
                }
            }
            // At most 300 of a node's, spread over it.
            let every = near.len().div_ceil(300).max(1);
            targets.extend(near.into_iter().step_by(every));
        }
        assert!(off_grid > 1_000, "{off_grid} points off the grid stood on");
        let (mut found, mut mouths) = (0, 0);
        for &(node, p) in &targets {
            let t = Target::new(node, p);
            for reach in REACHES {
                let first = within(g, t, reach, None);
                let all = within(&mut EveryRing(&mut *g), t, reach, None);
                assert_eq!(first, all, "{p:?} on {node:?}, reach {reach}");
                found += usize::from(first.is_some());
                // Any walker's search is [`within`]'s, then the doorways' mouths when it found none.
                if first.is_none() {
                    let first_any = within_any(g, t, reach);
                    let all_any = within_any(&mut EveryRing(&mut *g), t, reach);
                    assert_eq!(first_any, all_any, "any walker: {p:?} on {node:?}, reach {reach}");
                    mouths += usize::from(first_any.is_some());
                }
            }
        }
        assert!(
            found > 1_000 && mouths > 10,
            "the rings found places for {found} targets ({} looked at, {mouths} only at a doorway's mouth)",
            targets.len()
        );
    });
    // The passage test, at every other point of each grid.
    let view = town.view();
    let half = usize::try_from(2 * STEP).unwrap();
    for &(node, y, x0, x1, z0, z1) in &grids {
        for x in (x0..=x1).step_by(half) {
            for z in (z0..=z1).step_by(half) {
                let p = Vec3::new(x, y, z);
                assert_eq!(
                    view.in_passage(node, p),
                    in_passage(&buildings, &[], ground, node, p),
                    "{p:?} on {node:?}"
                );
            }
        }
    }
}

/// Open ground with a board on it, 1.6 m by 0.4 m round the origin: where it is wet, no body stands; a walk to or from
/// what is `behind` goes round by 10 m; `mouth` is a doorway's mouth. The walks measured on it are counted.
struct Yard {
    wet: fn(Vec3) -> bool,
    behind: Box<dyn Fn(Vec3) -> bool>,
    mouth: fn(Vec3) -> bool,
    walks: usize,
}

fn yard(behind: impl Fn(Vec3) -> bool + 'static) -> Yard {
    Yard {
        wet: |_| false,
        behind: Box::new(behind),
        mouth: |_| false,
        walks: 0,
    }
}

impl Ground for Yard {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let clear = p.x.abs() > 1_080_000 || p.z.abs() > 480_000;
        (clear && !(self.wet)(p)).then_some((p, p))
    }
    fn passage(&self, _: Id, p: Vec3) -> bool {
        (self.mouth)(p)
    }
    fn mouth(&self, _: Id, p: Vec3) -> bool {
        (self.mouth)(p)
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        self.walks += 1;
        let round = if (self.behind)(a) == (self.behind)(b) {
            0
        } else {
            10_000_000
        };
        Some(flat(a, b) + round)
    }
}

/// The board's stand point, 0.8 m before its middle.
fn front() -> Target {
    Target::new(node(), Vec3::new(0, 0, 800_000))
}

/// How far apart two of them rest.
const BESIDE: i64 = 560_000;

/// A move at the board's middle, its reach 600 mm, with those of `at` at rest.
fn taken_by(at: &[Vec3]) -> Taken {
    Taken {
        rested: true,
        by: Some(node()),
        contact: [0, 65_000],
        outline: Some(box_ring(800_000, 200_000).map(|p| [p.x, p.z])),
        within: 830_000,
        rests: at.iter().map(|p| ([p.x, p.z], BESIDE)).collect(),
    }
}

/// Everyone who finds a place, one after the other from before the board and from behind it, the one on the stand point
/// first, until none is left. The move touches the board at `contact`.
fn filled(g: &mut Yard, contact: [i64; 2]) -> Vec<Vec3> {
    let mut at = vec![front().point()];
    for k in 0..100 {
        let from = Vec3::new(0, 0, if k % 2 == 0 { -4_000_000 } else { 4_000_000 });
        let taken = Taken {
            contact,
            ..taken_by(&at)
        };
        match past_taken(g, front(), &taken, (node(), from)) {
            Some(p) => at.push(p),
            None => return at,
        }
    }
    panic!("a place for everybody: {at:?}")
}

/// #10293: a move at the board's middle, its reach 600 mm, whose stand point 0.8 m before it somebody rests on. Each who
/// comes ends on a free place before the board, those from behind it too, at the two radii bodies keep at rest from
/// everyone there while such a place is left, then as near as a walk passes one; never past the fence; then none is left.
#[test]
fn a_stand_point_somebody_rests_on_is_passed_over_for_a_place_the_move_reaches_from() {
    let ring = box_ring(800_000, 200_000).map(|p| [p.x, p.z]);
    let all = |fence: i64| filled(&mut yard(move |p| p.x > fence), [0, 65_000]);
    for fence in [i64::MAX, 700_000] {
        let at = all(fence);
        let apart = |k: usize| at[..k].iter().map(|q| flat(*q, at[k])).min().unwrap();
        let wide = (1..at.len()).take_while(|&k| apart(k) >= BESIDE).count();
        println!(
            "fence at {fence}: {wide} places at two radii, {} in all: {at:?}",
            at.len() - 1
        );
        assert!(wide >= 2, "{at:?}");
        assert!(
            (1..at.len()).all(|k| apart(k) >= crate::unstick::APART),
            "{at:?}"
        );
        assert!(at.iter().all(|p| p.z > 65_000 && p.x <= fence), "{at:?}");
        let reached = |p: &Vec3| {
            let box_ = crate::reach::to_ring([p.x, p.z], &ring);
            box_.min(crate::reach::flat([p.x, p.z], [0, 65_000])) <= 830_000
        };
        assert!(at.iter().all(reached), "{at:?}");
    }
    assert!(all(i64::MAX).len() > all(700_000).len());
}

/// Something as wide as the board stands on its stand point, so nobody stands before it: the move is made from its near
/// side, whichever way one comes, from where one stands if it reaches from there, never through a wall, and from
/// nowhere when every place left is behind one.
#[test]
fn a_covered_stand_point_is_passed_over_for_a_place_on_any_side_the_move_reaches_from() {
    let mut g = yard(|_| false);
    g.wet = |p| p.z > 200_000 && p.x.abs() < 1_700_000;
    let look = Taken {
        rested: false,
        by: None,
        ..taken_by(&[])
    };
    for from in [[0, 4_000_000], [0, -4_000_000], [4_000_000, 0]] {
        let from = Vec3::new(from[0], 0, from[1]);
        let mut to = |open: &dyn Fn([i64; 2], [i64; 2]) -> bool| {
            reached_from(&mut g, front(), &look, (node(), from), open)
        };
        let at = to(&|_, _| true).expect("a place");
        assert!(look.reached_at(at) && at.z <= 200_000, "{from:?}: {at:?}");
        // A fence along the far side leaves the two ends; one all round leaves nothing.
        let at = to(&|a, _| a[1] > -200_000).expect("an end of it");
        assert!(
            at.x.abs() > 1_080_000 && at.z > -200_000,
            "{from:?}: {at:?}"
        );
        assert_eq!(to(&|_, _| false), None);
    }
    let from = Vec3::new(300_000, 0, -700_000);
    let stays = reached_from(&mut g, front(), &look, (node(), from), &|_, _| true);
    assert_eq!(stays, Some(from));
}

/// A move that touches its thing at the stand point itself is made from before the thing too, never from behind it.
#[test]
fn a_move_at_its_own_stand_point_is_made_from_before_its_thing_too() {
    let at = filled(&mut yard(|_| false), [0, 800_000]);
    println!("{} before it: {at:?}", at.len());
    assert!(at.len() > 3 && at.iter().all(|p| p.z > 0), "{at:?}");
}

/// Whoever comes from where no body stands, out of the water or off the ground's edge, has a free place as well, on the
/// stand point's side of the wall between them.
#[test]
fn one_who_comes_from_no_ground_has_a_place_past_a_taken_stand_point_too() {
    let mut g = yard(|p| p.x > 100_000 || p.z > 900_000);
    g.wet = |p| p.z > 3_000_000;
    let from = (node(), Vec3::new(0, 0, 4_000_000));
    let t = front();
    let at = past_taken(&mut g, t, &taken_by(&[t.point()]), from);
    println!("from the water: {at:?}");
    let at = at.expect("a free place");
    assert!(at.x <= 100_000 && at.z <= 900_000, "{at:?}");
    assert!(flat(at, t.point()) >= BESIDE, "{at:?}");
}

/// A stand point in a recess, everything outside it a long way round: with no other place in it the answer takes a
/// bounded number of walks, however far the move reaches; and a free place in it is found from far and near.
#[test]
fn a_taken_stand_point_in_a_recess_is_answered_after_a_bounded_number_of_walks() {
    const MOST: usize = 130;
    let t = front();
    let recess = |half: i64| yard(move |p| p.x.abs() > half || p.z > 1_100_000);
    let mut most = 0;
    for from in [[3_000_000, 4_000_000], [0, 40_000_000]] {
        let from = (node(), Vec3::new(from[0], 0, from[1]));
        for within in [830_000, 20_000_000] {
            let taken = Taken {
                within,
                ..taken_by(&[t.point()])
            };
            let mut g = recess(150_000);
            assert_eq!(past_taken(&mut g, t, &taken, from), None);
            println!("from {:?}, reach {within}: {} walks", from.1, g.walks);
            most = most.max(g.walks);
            let mut g = recess(450_000);
            let at = past_taken(&mut g, t, &taken, from).expect("the free place in it");
            println!("  {at:?} after {} walks", g.walks);
            assert!(at.x.abs() <= 450_000 && at.z <= 1_100_000, "{at:?}");
        }
    }
    assert!(most <= MOST, "{most} walks");
}

/// With somebody on the stand point, one the move reaches from where it stands stays there, however near the others
/// are; not one behind the board or past a fence from its stand point.
#[test]
fn one_the_move_reaches_from_where_it_stands_stays_there() {
    let t = front();
    let others = filled(&mut yard(|_| false), [0, 65_000]);
    let stays = |g: &mut Yard, x: i64, z: i64| {
        let from = Vec3::new(x, 0, z);
        past_taken(g, t, &taken_by(&others), (node(), from)) == Some(from)
    };
    assert!(stays(&mut yard(|_| false), 200_000, 1_000_000));
    assert!(!stays(&mut yard(|_| false), 0, -500_000), "from behind it");
    let mut fence = yard(|p| p.x > 700_000);
    assert!(!stays(&mut fence, 900_000, 700_000), "past the fence");
}

/// One a far-reaching move (a look, 20 m) reaches from where it stands stays there only as near the stand point as a
/// place it is given may lie: from 10 m off it walks up, and once there it stays.
#[test]
fn one_far_off_walks_up_though_the_move_reaches_from_there() {
    let t = front();
    let look = Taken {
        within: 20_000_000,
        ..taken_by(&[t.point()])
    };
    let mut g = yard(|_| false);
    let mut from = |z: i64| past_taken(&mut g, t, &look, (node(), Vec3::new(0, 0, z)));
    let up = from(10_800_000).expect("a place");
    println!("{} mm from the stand point", flat(up, t.point()) / 1000);
    assert!(flat(up, t.point()) <= TAKEN_MOST, "{up:?}");
    assert!(flat(up, t.point()) >= BESIDE, "{up:?}");
    let near = Vec3::new(0, 0, 3_700_000);
    assert_eq!(from(near.z), Some(near), "2.9 m off");
    let past = from(3_900_000).expect("a place");
    assert!(flat(past, t.point()) <= TAKEN_MOST, "3.1 m off: {past:?}");
}

/// A place nearer to those at rest, as far off as a walk passes them, comes before one in a doorway's mouth.
#[test]
fn a_place_near_those_at_rest_comes_before_a_doorways_mouth() {
    let t = front();
    let mut g = yard(|_| false);
    g.mouth = |p| flat(p, front().point()) >= 500_000;
    let from = (node(), Vec3::new(0, 0, 4_000_000));
    let at = past_taken(&mut g, t, &taken_by(&[t.point()]), from).expect("a place");
    println!("{} mm from the one at rest", flat(at, t.point()) / 1000);
    assert!(flat(at, t.point()) < 500_000, "{at:?}");
}

/// Open ground with two trees by the origin: no body stands within 0.5 m of one, and a walk that close to one goes
/// round it, longer by this much, µm.
struct Trees(i64);

impl Trees {
    fn near(a: Vec3, b: Vec3) -> usize {
        let trees = [(-600_000, 420_000), (300_000, 650_000)].map(|(x, z)| Vec3::new(x, 0, z));
        (trees.into_iter())
            .filter(|t| to_segment(*t, a, b) < 500_000)
            .count()
    }
}

impl Ground for Trees {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        (Trees::near(p, p) == 0).then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b) + self.0 * Trees::near(a, b) as i64)
    }
}

/// The known cost of #5592, on made-up ground: of four sent to a point with trees beside it, the last ends 1.4 m off on
/// its own side though a place 0.7 m off, past the point, is free. The way there goes round a tree, 80 mm longer, and
/// that makes it dearer by 50 mm; were it straight, the last would have the nearer place.
#[test]
fn the_last_of_four_ends_farther_off_where_the_nearer_place_is_a_longer_walk() {
    let id = |n: u64| Id::new(replica::ids::Scope([0x92; 16]), n).expect("an id");
    let from = [
        (5_700, -3_991),
        (2_594, -9_047),
        (-1_362, 1_064),
        (-6_245, 2_397),
    ];
    let asks: Vec<Ask> = (1..)
        .zip(from)
        .map(|(n, (x, z))| Ask {
            who: id(n),
            order: id(100 + n),
            node: node(),
            from: Vec3::new(x * 1_000, 0, z * 1_000),
            target: target(0),
            carried: false,
        })
        .collect();
    let given = |round: i64| {
        let mut spots = Spots::new();
        spots.write(&mut Trees(round), &asks, 0).expect("a pass");
        let place = |a: &Ask| {
            spots
                .of(a.who, &a.target)
                .expect("answered")
                .expect("a place")
        };
        (asks.iter().map(place))
            .map(|p| (p.x / 1_000, p.z / 1_000))
            .collect::<Vec<_>>()
    };
    let three = [(0, 0), (0, -700), (-606, -350)];
    assert_eq!(
        given(80_000),
        [&three[..], &[(-1_212, 700)]].concat(),
        "1.4 m off"
    );
    assert_eq!(given(0), [&three[..], &[(606, -350)]].concat(), "0.7 m off");
}

/// A target in a box nobody stands in, half a metre round it, and a wall west of it. The way round the wall is 20 m,
/// when `open`; else there is none.
struct Divided {
    open: bool,
    /// The wall's middle west to east, and how near that nobody stands, µm; none when it is not built.
    wall: Option<(i64, i64)>,
    /// Whether nobody stands between 1.5 m and 7.4 m of the target east of the wall (they walk there).
    moat: bool,
}

const FAR_WALL: (i64, i64) = (-1_000_000, 300_000);

impl Divided {
    fn divider(&self) -> Option<[[i64; 2]; 4]> {
        let (w, e) = self.wall.map(|(x, _)| (x - 50_000, x + 50_000))?;
        Some([
            [w, -9_000_000],
            [e, -9_000_000],
            [e, 9_000_000],
            [w, 9_000_000],
        ])
    }
}

impl Ground for Divided {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let off = p.x.abs().max(p.z.abs());
        let in_wall = (self.wall).is_some_and(|(x, half)| (p.x - x).abs() < half);
        let in_moat = self.moat && p.x > -1_000_000 && (1_500_000..7_400_000).contains(&off);
        (off >= 500_000 && !in_wall && !in_moat).then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        let round =
            (self.divider()).is_some_and(|d| crate::reach::crosses(&d, [a.x, a.z], [b.x, b.z]));
        (!round || self.open).then(|| flat(a, b) + if round { 20_000_000 } else { 0 })
    }
    fn overflow_at(&self, n: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        vec![(n, p)]
    }
    fn walls(&self, _: Id, _: Vec3, _: i64) -> Vec<[[i64; 2]; 4]> {
        self.divider().into_iter().collect()
    }
}

/// Asker `n`'s order `order` to the divided target, from `x` west to east and `z`, µm.
fn to_divided(n: u64, order: u64, x: i64, z: i64) -> Ask {
    let id = |s, n| Id::new(replica::ids::Scope([s; 16]), n).unwrap();
    Ask {
        who: id(0x21, n),
        order: id(0x22, order),
        node: node(),
        from: Vec3::new(x, 0, z),
        target: target(0),
        carried: false,
    }
}

/// The place beside a target nobody stands on is on its own side of the wall however long the way round; behind the
/// wall only when no way leads there, and then the grant says so. A new order asks again: the way may have opened.
#[test]
fn a_place_beside_a_target_is_behind_a_wall_only_when_no_way_leads_round_it() {
    let mut spots = Spots::new();
    let mut asked = |open: bool, order: u64| {
        let mut g = Divided {
            open,
            wall: Some(FAR_WALL),
            moat: false,
        };
        let ask = to_divided(1, order, -3_000_000, 0);
        spots.write(&mut g, &[ask], 0).unwrap();
        let got = spots.granted(ask.who, &target(0)).expect("answered");
        let got = got.expect("granted");
        (got.at.x > -1_000_000, got.behind)
    };
    assert_eq!(asked(false, 1), (false, true), "no way round");
    assert_eq!(asked(true, 1), (false, true), "the same order keeps it");
    assert_eq!(asked(true, 2), (true, false), "a new one goes round");
    assert_eq!(asked(false, 2), (true, false), "and keeps that");
}

/// A wall put up between a body's place and the target since the place was granted: the same order keeps the place, a
/// new one to the same target asks which side it is on, and goes round, or is told when no way leads there.
#[test]
fn a_new_order_to_the_same_target_sees_a_wall_put_up_since() {
    for open in [true, false] {
        let mut g = Divided {
            open,
            wall: None,
            moat: false,
        };
        let mut spots = Spots::new();
        let mut asked = |g: &mut Divided, order: u64| {
            let ask = to_divided(1, order, -3_000_000, 0);
            spots.write(g, &[ask], order as i64).unwrap();
            let got = spots.granted(ask.who, &target(0)).expect("answered");
            spots.invalidate_geometry();
            got.expect("granted")
        };
        let first = asked(&mut g, 1);
        assert!(first.at.x < -600_000 && !first.behind, "{first:?}");
        g.wall = Some((-550_000, 50_000));
        assert_eq!(asked(&mut g, 1), first, "the same order keeps it");
        let then = asked(&mut g, 2);
        assert_eq!(
            (then.at.x > -500_000, then.behind),
            (open, !open),
            "{then:?}"
        );
    }
}

/// A crowd fills the target's own side: the others are given places of the overflow round it, none behind the wall.
#[test]
fn a_crowd_overflows_on_the_targets_own_side_of_a_wall() {
    let mut g = Divided {
        open: true,
        wall: Some(FAR_WALL),
        moat: true,
    };
    let asks: Vec<Ask> = (0..30)
        .map(|k| to_divided(1 + k, 100 + k, 20_000_000, k as i64 * 1_000_000))
        .collect();
    let mut spots = Spots::new();
    for at in 0..20 {
        spots.write(&mut g, &asks, at).unwrap();
    }
    let got = granted_all(&spots, &asks);
    let overflowed = got.iter().flatten().filter(|p| p.overflow).count();
    println!("{overflowed} of {} overflowed", got.len());
    assert!(overflowed > 0, "its own side is full: {got:?}");
    for p in &got {
        let p = p.expect("a place for each");
        assert!(!p.behind && p.at.x > -1_000_000, "on its own side: {p:?}");
    }
}

/// Places held behind the wall are no crowd at the target: with no way to its own side, each one more is told that it
/// stands behind the wall, and none is given a place of the overflow there as if it had come.
#[test]
fn a_crowd_behind_a_wall_is_told_so_and_does_not_overflow() {
    let mut g = Divided {
        open: false,
        wall: Some(FAR_WALL),
        moat: false,
    };
    let asks: Vec<Ask> = (0..4)
        .map(|k| to_divided(1 + k, 100 + k, -3_000_000, k as i64 * 1_000_000))
        .collect();
    let mut spots = Spots::new();
    for at in 0..5 {
        spots.write(&mut g, &asks, at).unwrap();
    }
    for p in granted_all(&spots, &asks) {
        let p = p.expect("a place for each");
        assert!(p.behind && !p.overflow, "behind the wall: {p:?}");
    }
}

/// A thing in a small room full of furniture: the only floor by it is a patch 0.3 m wide, 1.05 m north of it, which the
/// rings a pitch apart miss. South of 3 m lies the next room, seen through the open doorway, or behind a wall.
struct Nook {
    wall: bool,
    /// Whether a walk leads to the patch.
    open: bool,
    /// Whether there is floor at one place of the rings too, 1.4 m off to the north-east ([`BY_RINGS`]).
    ring: bool,
}

const BY_RINGS: Vec3 = Vec3 {
    x: 1_212_000,
    y: 0,
    z: 700_000,
};

impl Nook {
    fn patch(p: Vec3) -> bool {
        p.x.abs() <= 150_000 && (p.z - 1_050_000).abs() <= 150_000
    }
}

impl Ground for Nook {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let ring = self.ring && flat(p, BY_RINGS) < 20_000;
        (Nook::patch(p) || ring || p.z < -3_000_000).then_some((p, p))
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        let round = (a.z > 0) != (b.z > 0);
        (!round || self.open).then(|| flat(a, b) + if round { 1_000_000 } else { 0 })
    }
    fn walls(&self, _: Id, _: Vec3, _: i64) -> Vec<[[i64; 2]; 4]> {
        let (w, s, n) = (9_000_000, -2_900_000, -2_800_000);
        let wall = [[-w, s], [w, s], [w, n], [-w, n]];
        self.wall.then_some(wall).into_iter().collect()
    }
}

/// A [`Nook`] that keeps where each walk measured on it led.
struct Counted(Nook, Vec<Vec3>);

impl Ground for Counted {
    fn stand(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(node, p)
    }
    fn passage(&self, node: Id, p: Vec3) -> bool {
        self.0.passage(node, p)
    }
    fn walk(&mut self, from: Id, a: Vec3, to: Id, b: Vec3) -> Option<i64> {
        self.1.push(b);
        self.0.walk(from, a, to, b)
    }
}

/// A walk may be a search across the whole world: one asker's walk to a place is measured once, though closer places
/// are looked for, and none to a farther one before them where no place of the rings is near.
#[test]
fn looking_for_a_closer_place_measures_no_walk_twice() {
    for (ring, open) in [(false, true), (false, false), (true, false)] {
        let nook = Nook {
            wall: false,
            open,
            ring,
        };
        let mut g = Counted(nook, Vec::new());
        let mut spots = Spots::new();
        let ask = to_divided(1, 1, 0, -5_000_000);
        spots.write(&mut g, &[ask], 0).unwrap();
        let got = spots.granted(ask.who, &target(0)).expect("answered");
        assert_eq!(Nook::patch(got.expect("granted").at), open);
        let to = g.1;
        println!("ring {ring}, open {open}: {} walks", to.len());
        assert!(to.iter().any(|&p| Nook::patch(p)), "{to:?}");
        assert!(!open || to.iter().all(|&p| Nook::patch(p)), "{to:?}");
        let twice = (1..to.len()).find(|&i| to[..i].contains(&to[i]));
        assert_eq!(twice, None, "{to:?}");
    }
}

/// The patch by the thing is found, and the same again after a change of the ground; with no way to it, a place behind
/// the wall is said to be so, though every place of the rings lies there.
#[test]
fn a_place_by_a_thing_in_a_full_room_is_found_before_one_in_the_next_room() {
    for (wall, open) in [(false, true), (true, true), (true, false)] {
        let mut g = Nook {
            wall,
            open,
            ring: false,
        };
        let mut spots = Spots::new();
        let ask = to_divided(1, 1, 0, -5_000_000);
        spots.write(&mut g, &[ask], 0).unwrap();
        let got = spots.granted(ask.who, &target(0)).expect("answered");
        let got = got.expect("granted");
        println!("wall {wall}, open {open}: {got:?}");
        assert_eq!((Nook::patch(got.at), got.behind), (open, !open), "{got:?}");
        spots.invalidate_geometry();
        spots.write(&mut g, &[ask], 1).unwrap();
        assert_eq!(spots.granted(ask.who, &target(0)), Some(Ok(got)), "kept");
        assert!(spots.revoked().is_empty(), "not sent again");
        // Two at the thing: the second finds no room on the patch, and is given the next room as before.
        let second = to_divided(2, 2, 0, -5_000_000);
        spots.write(&mut g, &[ask, second], 2).unwrap();
        let next = spots.granted(second.who, &target(0)).expect("answered");
        let next = next.expect("granted");
        assert!(!Nook::patch(next.at) && next.behind == wall, "{next:?}");
    }
}

/// A place of the rings by the thing is taken when it is free. Once somebody at rest has stood there, or holds it, the
/// closer patch is found for the next; what the one after is given never depends on whether a table nobody holds was
/// dropped in between.
#[test]
fn a_closer_place_is_no_other_when_the_table_was_dropped() {
    let run = |sweep: bool| {
        let mut g = Nook {
            wall: false,
            open: true,
            ring: true,
        };
        let mut spots = Spots::new();
        let asks: Vec<Ask> = (1..=4).map(|n| to_divided(n, n, 0, -5_000_000)).collect();
        let rests = [(asks[3].who, node(), BY_RINGS, Size::Standard)];
        let mut at = 0;
        let mut pass = |who: &[usize], rests: &[(Id, Id, Vec3, Size)]| {
            let sent: Vec<_> = who.iter().map(|&i| (asks[i], Size::Standard)).collect();
            if sweep {
                spots.sweep();
            }
            at += 1;
            spots
                .write_sized(&mut Standard(&mut g), &sent, rests, at)
                .unwrap();
            let of = |&i: &usize| spots.granted(asks[i].who, &target(0)).unwrap().unwrap().at;
            who.iter().map(of).collect::<Vec<_>>()
        };
        let first = pass(&[0], &rests);
        pass(&[], &[]);
        [first, pass(&[1], &[]), pass(&[1, 2], &[])]
    };
    let kept = run(false);
    println!("{kept:?}");
    let near = |p: &Vec3| flat(*p, BY_RINGS) < 20_000;
    assert!(Nook::patch(kept[0][0]), "the rings' place is shut");
    assert!(near(&kept[1][0]), "free again, it is given");
    assert!(near(&kept[2][0]) && Nook::patch(kept[2][1]), "two at it");
    assert_eq!(kept, run(true), "with every table dropped");
}

/// A thing in a room of 4 m with floor for one body by it, and the open ground outside its walls.
struct Hut;

impl Ground for Hut {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let ok = match n == deck() {
            true => flat(p, Vec3::new(0, 0, 700_000)) < 100_000,
            false => p.x.abs().max(p.z.abs()) > 2_400_000,
        };
        ok.then_some((p, p))
    }
    fn local(&self, _: Id, w: Vec3) -> Option<Vec3> {
        Some(w)
    }
    fn passage(&self, _: Id, _: Vec3) -> bool {
        false
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
    fn overflow_at(&self, _: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        vec![(open_ground(), p)]
    }
    fn walls(&self, _: Id, _: Vec3, _: i64) -> Vec<[[i64; 2]; 4]> {
        let (i, o) = (2_000_000, 2_100_000);
        let side =
            |x: [i64; 2], z: [i64; 2]| [[x[0], z[0]], [x[1], z[0]], [x[1], z[1]], [x[0], z[1]]];
        vec![
            side([-o, o], [i, o]),
            side([-o, o], [-o, -i]),
            side([i, o], [-o, o]),
            side([-o, -i], [-o, o]),
        ]
    }
}

/// The room is full: the next one waits outside its wall, and the grant says that a wall stands between.
#[test]
fn a_place_out_of_doors_for_a_thing_in_a_room_is_behind_its_wall() {
    let asks: Vec<Ask> = deck_asks(3);
    let mut spots = Spots::new();
    for at in 0..5 {
        spots.write(&mut Hut, &asks, at).unwrap();
    }
    let got = granted_all(&spots, &asks);
    let sides: Vec<_> = (got.iter().flatten())
        .map(|g| (g.overflow, g.behind))
        .collect();
    println!("{got:?}");
    assert_eq!(sides, [(false, false), (true, true), (true, true)]);
}

/// A small kitchen, 2 m each way from its table's middle (nobody stands within 0.6 m of that), and the living room east
/// of its wide doorway: one floor, no wall across the line of sight.
struct House {
    /// The floor's rooms are named.
    named: bool,
    /// Neither wall nor doorway lies between the two.
    open: bool,
}

const DOOR_X: i64 = 2_000_000;

impl House {
    fn room_id(living: bool) -> Id {
        Id::new(replica::ids::Scope([0x71; 16]), 1 + u64::from(living)).unwrap()
    }
}

impl Ground for House {
    fn stand(&self, _: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let table = flat(p, Vec3::ZERO) < 600_000;
        let west = p.x > -900_000 && p.z.abs() < 900_000;
        let living = p.x > DOOR_X && p.x < 8_000_000 && p.z.abs() < 3_000_000;
        (!table && west && p.x <= DOOR_X || living).then_some((p, p))
    }
    fn passage(&self, _: Id, p: Vec3) -> bool {
        !self.open && (p.x - DOOR_X).abs() < 700_000
    }
    fn walk(&mut self, _: Id, a: Vec3, _: Id, b: Vec3) -> Option<i64> {
        Some(flat(a, b))
    }
    fn overflow_at(&self, _: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        vec![(open_ground(), p)]
    }
    fn room(&self, _: Id, p: Vec3) -> Option<Id> {
        self.named.then(|| House::room_id(p.x > DOOR_X))
    }
}

/// Every place by a table in a small kitchen is taken: the next is refused by name, never sent to the living room or out
/// of the house. On a floor with no rooms named, and in a kitchen open to the living room without a doorway between, it
/// is given the nearest place there is, as before.
#[test]
fn a_full_kitchen_sends_nobody_to_the_next_room() {
    for (named, open) in [(true, false), (false, false), (true, true)] {
        let mut g = House { named, open };
        let asks: Vec<Ask> = (1..=30).map(|n| to_divided(n, n, 7_000_000, 0)).collect();
        let mut spots = Spots::new();
        for at in 0..30 {
            spots.write(&mut g, &asks, at).unwrap();
        }
        let got: Vec<_> = (asks.iter())
            .map(|a| spots.granted(a.who, &target(0)).expect("answered"))
            .collect();
        let inside = |p: &Granted| p.at.x < DOOR_X && !p.overflow;
        let (by, off): (Vec<&Granted>, Vec<&Granted>) =
            got.iter().flatten().partition(|p| inside(p));
        let none = got.iter().filter(|p| **p == Err("spot-none-free")).count();
        println!(
            "named {named}, open {open}: {} by it, {} off, {none} refused",
            by.len(),
            off.len()
        );
        assert!(by.len() > 1, "the kitchen has places");
        let shut = named && !open;
        assert_eq!((off.is_empty(), none > 0), (shut, shut), "{got:?}");
        assert!(
            off.iter().all(|p| !p.behind),
            "none is told it stopped short: {off:?}"
        );
    }
}

/// A house whose kitchen nobody in the living room can walk into.
struct Shut(House);

impl Ground for Shut {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.0.passage(n, p)
    }
    fn walk(&mut self, n: Id, a: Vec3, m: Id, b: Vec3) -> Option<i64> {
        let one_side = (a.x > DOOR_X) == (b.x > DOOR_X);
        one_side.then(|| self.0.walk(n, a, m, b)).flatten()
    }
    fn overflow_at(&self, _: Id, _: Vec3) -> Vec<(Id, Vec3)> {
        Vec::new()
    }
    fn room(&self, n: Id, p: Vec3) -> Option<Id> {
        self.0.room(n, p)
    }
}

/// Who can only come as far as the next room is told so, and is told so again for a new order once the ground was made
/// anew: its place there is no place at the table.
#[test]
fn a_place_held_in_the_next_room_is_still_none_at_the_thing_once_the_ground_is_made_anew() {
    let mut g = Shut(House {
        named: true,
        open: false,
    });
    let mut spots = Spots::new();
    let mut asked = |order: u64, anew: bool| {
        let ask = to_divided(1, order, 5_000_000, 0);
        if anew {
            spots.invalidate_geometry();
        }
        for at in 0..3 {
            spots.write(&mut g, &[ask], at).unwrap();
        }
        let got = spots.granted(ask.who, &target(0)).expect("answered");
        got.expect("a place in the living room")
    };
    let got = [(1, false), (2, false), (3, true)].map(|(order, anew)| asked(order, anew));
    println!("{got:?}");
    assert!(
        got.iter().all(|p| p.at.x > DOOR_X && p.behind),
        "in the next room, and said to be: {got:?}"
    );
}

/// A house whose table stands on the porch, just outside its door: in no room.
struct Porch(House);

impl Ground for Porch {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.0.passage(n, p)
    }
    fn walk(&mut self, n: Id, a: Vec3, m: Id, b: Vec3) -> Option<i64> {
        self.0.walk(n, a, m, b)
    }
    fn overflow_at(&self, n: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        self.0.overflow_at(n, p)
    }
    fn room(&self, n: Id, p: Vec3) -> Option<Id> {
        (p.x > DOOR_X).then(|| self.0.room(n, p)).flatten()
    }
}

/// A table on the porch, just outside a door the asker means: its places are the porch's, and one whom they have no
/// room for waits near it as at any thing out of doors, never refused for a room.
#[test]
fn a_full_porch_is_no_full_room() {
    let mut g = Porch(House {
        named: true,
        open: false,
    });
    let asks: Vec<Ask> = (1..=30).map(|n| to_divided(n, n, 7_000_000, 0)).collect();
    let mut spots = Spots::new();
    for at in 0..30 {
        spots.write(&mut g, &asks, at).unwrap();
    }
    let got = granted_all(&spots, &asks);
    assert!(got.iter().all(Option::is_some), "each has a place: {got:?}");
    let first = got[0].unwrap();
    assert!(
        first.at.x < DOOR_X && !first.behind,
        "on the porch: {first:?}"
    );
}

/// One who got up beside the table is at it, though another stands so near that no place is free: it stays where it is.
/// One farther off than [`CLOSE`] is refused, and one who stands nearer than the place it would be given stays too.
#[test]
fn one_who_stands_by_a_thing_already_is_at_it() {
    let rest = |n: u64, x: i64, z: i64| {
        let id = Id::new(replica::ids::Scope([0x23; 16]), n).unwrap();
        (id, node(), Vec3::new(x, 0, z), Size::Standard)
    };
    // Those at rest fill the kitchen's floor: about the table, and by the asker, half a metre from it.
    let full: Vec<_> = [
        (-600, 700),
        (0, 800),
        (600, 700),
        (1_150, 450),
        (1_150, -200),
        (530, -760),
        (-650, -750),
        (-750, 100),
    ]
    .iter()
    .enumerate()
    .map(|(n, &(x, z))| rest(n as u64 + 1, x * 1_000, z * 1_000))
    .collect();
    let run = |from: (i64, i64), rests: &[(Id, Id, Vec3, Size)]| {
        let mut g = House {
            named: true,
            open: false,
        };
        let mut spots = Spots::new();
        let ask = to_divided(1, 1, from.0, from.1);
        let sent = [(ask, Size::Standard)];
        let mut ground = Standard(&mut g);
        spots.write_sized(&mut ground, &sent, rests, 0).unwrap();
        spots.granted(ask.who, &target(0)).expect("answered")
    };
    let by = (20_000, -800_000);
    let got = run(by, &full).expect("it is at the table");
    assert_eq!((got.at, got.behind), (Vec3::new(by.0, 0, by.1), false));
    assert_eq!(run((4_000_000, 0), &full), Err("spot-none-free"));
    // Nobody else there: a place nearer the table is walked to, as before.
    let free = run((1_200_000, 0), &[]).expect("a place");
    assert!(flat(free.at, Vec3::ZERO) < 1_200_000, "{free:?}");
}

/// #12085: what is looked for in a room because one asker can walk to no place there is not left for the next: sent to a
/// point by the doorway, a Soul stands further in, as it would had it asked alone, and not in the doorway's mouth.
#[test]
fn a_place_by_a_doorway_is_not_left_by_one_who_got_none() {
    let id = |n| Id::new(replica::ids::Scope([0x86; 16]), n).unwrap();
    let to = target(-3_500_000);
    // What each of those who ask one after another is told; `false`, one who can walk nowhere.
    let told = |walks: &[bool]| {
        let mut spots = Spots::new();
        let one = |(n, walks): (usize, &bool)| {
            let mut g = Full {
                free: vec![
                    // (at the doorway's mouth, beside the point they are sent to, which nobody can stand on)
                    [-3_300_000, -300_000, -3_100_000, 300_000],
                    [-1_500_000, -300_000, -1_400_000, 300_000],
                    // (where they ask from)
                    [-9_050_000, -50_000, -8_950_000, 50_000],
                ],
                open: false,
                cut_off: !walks,
            };
            let ask = Ask {
                who: id(n as u64 + 1),
                order: id(n as u64 + 101),
                node: node(),
                from: Vec3::new(-9_000_000, 0, 0),
                target: to,
                carried: false,
            };
            spots.write(&mut g, &[ask], 0).unwrap();
            spots.granted(ask.who, &to).expect("answered")
        };
        let told: Vec<_> = walks.iter().enumerate().map(one).collect();
        println!("#12085 {walks:?} told {told:?}");
        told
    };
    let alone = told(&[true]).remove(0).expect("granted");
    assert!(alone.at.x > -1_600_000, "further in: {alone:?}");
    let after = told(&[false, true]);
    assert!(after[0].is_err(), "{after:?}");
    assert_eq!(after[1].map(|g| (g.at, g.behind)), Ok((alone.at, false)));
}
