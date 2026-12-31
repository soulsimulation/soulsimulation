use super::*;

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

#[test]
fn i9202_leaves_deliberate_set_downs_and_recovery_out_of_the_count() {
    let at = ((Vec3::ZERO, replica::pose::Quat::IDENTITY), Some(0));
    for reason in ["souls:carry-blocked", "souls:carriers-apart"] {
        assert!(interrupted_delivery(reason, None, None));
        assert!(!interrupted_delivery(reason, Some((id(1), id(2))), None));
        assert!(!interrupted_delivery(reason, None, Some(at)));
    }
    for reason in ["souls:partner-left", "souls:lift-held", "souls:set-down"] {
        assert!(!interrupted_delivery(reason, None, None));
    }
}

/// #8998: a carrier held off its place by a body, no thing there, is told that body: the nearest in the square
/// ahead of it toward its place; one behind it or well aside is not in its way.
#[test]
fn a_body_ahead_of_a_held_carrier_is_named_and_one_behind_is_not() {
    let tree = Tree::start(id(1), Name::new("souls:place").unwrap());
    let (at, place) = (Vec3::ZERO, Vec3::new(1_000_000, 0, 0));
    let way = |others: &[(Id, [i64; 2])]| in_the_way(&tree, id(2), id(3), at, place, others);
    assert_eq!(way(&[]), None, "nothing in its way");
    assert_eq!(
        way(&[(id(4), [500_000, 100_000])]),
        Some(id(4)),
        "a body ahead"
    );
    assert_eq!(
        way(&[(id(4), [700_000, 0]), (id(5), [450_000, 0])]),
        Some(id(5)),
        "the nearer of two"
    );
    assert_eq!(way(&[(id(4), [-700_000, 0])]), None, "one behind it");
    assert_eq!(
        way(&[(id(4), [400_000, 1_200_000])]),
        None,
        "one well aside"
    );
}

/// #8998, the hiding rule: a body in a closed container is never named; the outermost closed container it is in
/// is, and a body in an open one is named itself.
#[test]
fn a_body_in_a_closed_container_is_told_as_the_container() {
    // 10 a closed crate on the ground (1), in it 11 an open box, in that 12 a body; 13 a body on the ground.
    let nodes = BTreeMap::from([
        (id(1), ("souls:ground".to_owned(), None)),
        (id(10), ("test:crate".to_owned(), Some(id(1)))),
        (id(11), ("test:box".to_owned(), Some(id(10)))),
        (id(12), ("souls:body".to_owned(), Some(id(11)))),
        (id(13), ("souls:body".to_owned(), Some(id(1)))),
    ]);
    let node = |n: Id| nodes.get(&n).cloned();
    let closed = BTreeSet::from(["test:crate".to_owned()]);
    assert_eq!(shown_by(&node, Some(&closed), id(12)), id(10));
    assert_eq!(shown_by(&node, Some(&closed), id(13)), id(13));
    assert_eq!(shown_by(&node, None, id(12)), id(12), "nothing closed");
    // A closed chest inside the closed crate, a body in the chest: the outer crate is told.
    let mut nested = nodes.clone();
    nested.insert(id(14), ("test:chest".to_owned(), Some(id(10))));
    nested.insert(id(15), ("souls:body".to_owned(), Some(id(14))));
    let node = |n: Id| nested.get(&n).cloned();
    let both = BTreeSet::from(["test:crate".to_owned(), "test:chest".to_owned()]);
    assert_eq!(
        shown_by(&node, Some(&both), id(15)),
        id(10),
        "the outermost of two"
    );
    let inner = BTreeSet::from(["test:chest".to_owned()]);
    assert_eq!(
        shown_by(&node, Some(&inner), id(15)),
        id(14),
        "the one that closes"
    );
}

/// #8998: the closed kinds come from the world's entries, not from its assembly, which a world with no structure
/// parts has none of: an engine with a closed kind and no assembly reads it.
#[test]
fn the_closed_kinds_are_read_with_no_assembly() {
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let rules = Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let e = Engine::new(
        Header::read(&fixture).unwrap(),
        rules,
        Vec::new(),
        Scope([8; 16]),
    );
    let entries = replica::rules::json::parse(
        r#"{"test:crate": {"format": "souls-entry/1", "kind": "test:crate", "owner": "thing",
                "closed": {"audience": {"rule": "creator"}, "fields": []}}}"#,
    )
    .unwrap();
    let e = e.with_loads(&Arc::new(entries));
    assert!(e.asm.is_none(), "no assembly");
    assert_eq!(e.closed, BTreeSet::from(["test:crate".to_owned()]));
}

/// #8844 review: the place a stage gives a body in its spot is read from the engine's entries as they are when it is
/// asked. A creator re-places the kind (the spot 1 m further along): the handle the walkers' follower guard was given
/// at the start reads the new place, with no restart. And a restart's activities, which a give reads the seated
/// taker's place by, read it too (before, a restart left them none, so every give to such a taker was refused).
#[test]
fn i8844_a_seated_bodys_place_is_read_from_the_entries_as_they_are_now() {
    use replica::rules::json::{Value as J, parse};
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let rules = Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let mut f = parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let J::Obj(top) = &mut f else { panic!("facts") };
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", J::Arr(a)) => a.push(
                parse(&format!(
                    r#"{{"ref":"core-stage@1","hash":"{:064x}","name":"core:stage","form":"point","layer":"solid","door":false,"mesh":false,"slots":2}}"#,
                    0x8844
                ))
                .unwrap(),
            ),
            ("things", J::Arr(a)) => a.push(
                parse(r#"{"id":"stage","def":"core-stage@1","ref":"core-stage@1","parent":null,"pose":[0,0,-6000,0],"world":[0,0,-6000,0],"scale_ppm":1000000,"name":"stage"}"#)
                    .unwrap(),
            ),
            _ => {}
        }
    }
    let im = import_eden::load(&f.to_json()).expect("the world loads");
    let (tree, stage) = (im.tree, im.nodes["stage"]);
    let entry = |x: i64| {
        parse(&format!(
            r#"{{"eden:stage": {{"format": "souls-entry/1", "kind": "eden:stage", "owner": "thing",
                    "points": {{"steps": {{"role": "stand", "at_mm": [0, 0, 3300], "yaw_mdeg": 180000}}}},
                    "slots": {{"spot_1": {{"admits": "body", "most": 1, "at_mm": [{x}, 940, 1800], "stand": "steps"}}}}}}}}"#
        ))
        .unwrap()
    };
    let mut e = Engine::new(
        Header::read(&fixture).unwrap(),
        rules,
        Vec::new(),
        Scope([8; 16]),
    )
    .with_loads(&Arc::new(entry(-3_150)));
    let guard = e.slot_points();
    let at = |points: &sim::setdown::SlotPoints| points(&tree, stage, 1).map(|g| g.at.x);
    assert_eq!(at(&*guard), Some(-3_150_000), "where the entry puts it");
    // Re-placed, as a creator's definition does: the guard's handle reads the new place at once.
    let moved = Arc::new(entry(-2_150));
    e.update_loads(&moved, Stated::for_tree(&moved, &tree));
    assert_eq!(
        at(&*guard),
        Some(-2_150_000),
        "the new place, with no restart"
    );
    // Restarted: the activities a give reads still have it.
    e.restore(&tree, &mut Controller::new(), &mut Slots::new())
        .expect("restored");
    let give = e
        .activities
        .slot_points
        .clone()
        .expect("a restart's activities read the entries");
    assert_eq!(at(&*give), Some(-2_150_000), "a give after a restart");
}

/// #8998: the points aside a held crew is told are only those whose carriers' way passes clear of every other body:
/// a body a metre north of the back takes the metre north away, as a wall would.
#[test]
fn the_points_aside_pass_clear_of_another_body() {
    let load = Load::board();
    let span = sim::activity::carry::SPAN;
    let fixed = Fixed::new(Vec::new());
    let from: Ends = ([0, 0], [-span, 0]);
    let bodies = [from.0, from.1];
    let aside = |others: &[[i64; 2]]| {
        clear_aside(
            &fixed,
            (&load, &[]),
            from,
            [1, 0],
            (Vec3::ZERO, &bodies, others),
            None,
            (&[], &[]),
        )
    };
    let none = aside(&[]);
    assert_eq!(
        none.first(),
        Some(&[0, 1_000_000]),
        "a metre north first: {none:?}"
    );
    let past = aside(&[[-span, 1_000_000]]);
    assert!(
        !past.is_empty() && !past.contains(&[0, 1_000_000]),
        "not north through the body: {past:?}"
    );
}
/// #9011: the way on from a point aside to the walk's goal, and the load's own sweep, keep clear of other bodies: a
/// body standing still on the goal line, or in the middle of the load's way aside, takes those points away; a point
/// told before, or where the crew was held, is never told again; and a body the crew is pressed against holds a
/// step only when the step brings it nearer.
#[test]
fn the_points_aside_keep_the_way_on_and_the_sweep_clear_of_bodies_and_are_told_once() {
    let load = Load::board();
    let span = sim::activity::carry::SPAN;
    let m = 1_000_000;
    let fixed = Fixed::new(Vec::new());
    let from: Ends = ([0, 0], [-span, 0]);
    let bodies = [from.0, from.1];
    // The goal 8 m east along the load's line: a body stands still 3 m east on that line, held by nobody.
    let goal: Ends = ([8 * m, 0], [8 * m - span, 0]);
    let on_line = [3 * m, 0];
    assert!(swing_clear(&fixed, &load, from, goal, true, &[], &[]));
    assert!(
        !swing_clear(
            &fixed,
            &load,
            ([0, m], [-span, m]),
            goal,
            true,
            &[],
            &[on_line]
        ),
        "from a metre north the way on swings back through it"
    );
    let aside = |others: &[[i64; 2]], (held, told): (&[[i64; 2]], &[[i64; 2]])| {
        clear_aside(
            &fixed,
            (&load, &[]),
            from,
            [1, 0],
            (Vec3::ZERO, &bodies, others),
            Some((goal, true)),
            (held, told),
        )
    };
    let all = aside(&[on_line], (&[], &[]));
    assert!(!all.is_empty(), "points round it");
    for p in &all {
        let shifted = ([p[0], p[1]], [p[0] - span, p[1]]);
        assert!(
            swing_clear(&fixed, &load, shifted, goal, true, &[], &[on_line]),
            "from {p:?} the way on is clear of the body: {all:?}"
        );
    }
    let hw = load.half_width;
    // The load's own sweep: a body in its middle, a metre and a half north, takes away the points north.
    let middle = [-span / 2, 1_500_000];
    assert!(!sweep_clear(
        from,
        ([0, 2 * m], [-span, 2 * m]),
        &[middle],
        hw
    ));
    assert!(sweep_clear(
        from,
        ([0, -2 * m], [-span, -2 * m]),
        &[middle],
        hw
    ));
    // The load's margin is a body's radius and its half width: a body 0.4 m beyond where the line between the
    // carriers ends up is within it, one 0.5 m beyond is not.
    assert!(!sweep_clear(
        from,
        ([0, m], [-span, m]),
        &[[-span / 2, 1_400_000]],
        hw
    ));
    assert!(sweep_clear(
        from,
        ([0, m], [-span, m]),
        &[[-span / 2, 1_500_000]],
        hw
    ));
    // Through clear_aside, with no goal: a body 0.6 m north of the load's middle, clear of both carriers' ways, is
    // in the load's own sweep north, so no point north is told.
    let swept = clear_aside(
        &fixed,
        (&load, &[]),
        from,
        [1, 0],
        (Vec3::ZERO, &bodies, &[[-span / 2, 600_000]]),
        None,
        (&[], &[]),
    );
    assert!(
        !swept.is_empty() && swept.iter().all(|p| p[1] <= 0),
        "not north through the body under the load: {swept:?}"
    );
    // Told once while another point is clear: what was told is not told again, and where the crew was held never.
    let first = aside(&[], (&[], &[]));
    assert!(!first.is_empty(), "points: {first:?}");
    let again = aside(&[], (&[[0, 0]], &[first[0]]));
    assert!(!again.contains(&first[0]), "{first:?} then {again:?}");
    assert!(again.iter().all(|p| p != &[0, 0]));
    // The same hold-up asked eight times from one spot is never told to set down while a point is clear: once
    // every clear point has been told, they are told again, but never a spot where the crew was held.
    let here = |told: &[[i64; 2]], held: &[[i64; 2]]| {
        clear_aside(
            &fixed,
            (&load, &[]),
            from,
            [1, 0],
            (Vec3::ZERO, &bodies, &[]),
            None,
            (held, told),
        )
    };
    let held = [[0, 0], [0, m]];
    let mut told: Vec<[i64; 2]> = Vec::new();
    for ask in 0..8 {
        let now = here(&told, &held);
        assert!(
            !now.is_empty(),
            "ask {ask}: told to set down; told before {told:?}"
        );
        assert!(
            !now.contains(&[0, m]),
            "ask {ask}: a spot where it was held: {now:?}"
        );
        told.extend(now);
    }
    // Pressed against a body: stepping away is clear, stepping into it is not.
    let pressed = [-span, -550_000];
    assert!(sweep_clear(from, ([0, m], [-span, m]), &[pressed], hw));
    assert!(!sweep_clear(from, ([0, -m], [-span, -m]), &[pressed], hw));
    // A body pressed against the board's edge (0.3 m off its line, within the margin): a step whose sweep would
    // pass through it is refused, though the load ends farther off; a step away is clear.
    let edge = [-span / 2, 300_000];
    assert!(!sweep_clear(from, ([0, m], [-span, m]), &[edge], hw));
    assert!(sweep_clear(from, ([0, -m], [-span, -m]), &[edge], hw));
}
