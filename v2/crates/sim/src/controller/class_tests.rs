use super::*;
use crate::ground::Piece;
use replica::bodies::{Class, Resource, Want};
use replica::ids::Scope;
fn fixture() -> (Id, Family, Surface) {
    let id = Id::new(Scope([0x65; 16]), 1).unwrap();
    let family = Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: vec![Resource {
            name: Name::new("souls:legs").unwrap(),
            class: Class::Locomotion,
            slot: None,
        }],
    };
    let pc = Piece {
        outline: vec![vec![
            [-10000, 0, -10000],
            [10000, 0, -10000],
            [10000, 0, 10000],
            [-10000, 0, 10000],
        ]],
        vertices: vec![
            [-10000, 0, -10000],
            [10000, 0, -10000],
            [10000, 0, 10000],
            [-10000, 0, 10000],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        ground: crate::gaits::Ground::Dry,
    };
    (id, family, Surface::new(id, vec![pc]))
}
#[test]
fn admitted_hover_survives_the_first_and_following_controller_ticks() {
    let (id, family, surface) = fixture();
    let build = Build {
        size: Size::Large,
        hover_mm: 900,
        ..Build::STANDARD
    };
    let body = surface
        .place_built(
            id,
            Frame {
                node: id,
                slot: None,
            },
            Vec3::ZERO,
            Quat::IDENTITY,
            build,
        )
        .unwrap();
    let mut c = Controller::new();
    c.add_built(family, body, build).unwrap();
    let shape = SkillShape {
        name: Name::new("souls:walk").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let driver = c.claim(id, &shape).unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let floors = BTreeMap::from([(id, surface)]);
    let mut previous_x = 0;
    for at in [50_000, 100_000] {
        let out = c.step_on_selected(
            |_, size, _| (size == Size::Large).then_some(&floors),
            50_000,
            at,
            1,
        );
        assert!(out.refused.is_empty());
        assert!(!out.samples.is_empty());
        assert!(c.body(id).unwrap().pose.position.x > previous_x);
        previous_x = c.body(id).unwrap().pose.position.x;
        assert_eq!(c.body(id).unwrap().pose.position.y, 900_000);
        assert_eq!(c.body(id).unwrap().pose.support, build.support(id));
    }
}
/// #11410: a floor that comes out a step higher or lower under one who stands takes them along, a little each tick;
/// more than a step, or one who sits, is refused as before. One held for a tick on the way (a load passes) gets there
/// all the same.
#[test]
fn who_stands_goes_a_step_up_or_down_with_the_floor() {
    struct Hold(bool);
    impl Joint for Hold {
        fn crews(&mut self, _: Micros) -> Vec<(Id, Vec<Id>)> {
            Vec::new()
        }
        fn has_obstacles(&self) -> bool {
            true
        }
        fn passes(&self, _: &Controller, _: [Moved; 2]) -> bool {
            !self.0
        }
        fn admit(
            &mut self,
            _: Id,
            _: Micros,
            _: &Controller,
            _: &dyn Fn(Id) -> Option<[Moved; 2]>,
        ) -> bool {
            true
        }
    }
    const TICK: Micros = 50_000;
    let step = crate::ground::STEP;
    let floor = |high: i64| {
        let (id, _, flat) = fixture();
        let mut pc = flat.pieces()[0].clone();
        let up = i32::try_from(high).unwrap();
        for v in pc.outline.iter_mut().flatten().chain(&mut pc.vertices) {
            v[1] += up;
        }
        Surface::new(id, vec![pc])
    };
    let (id, family, old) = fixture();
    let frame = Frame {
        node: id,
        slot: None,
    };
    let at = Vec3::new(1_000_000, 0, -1_000_000);
    for (high, sits, taken, held) in [
        (0, false, true, 0),
        (40, false, true, 0),
        (step, false, true, 0),
        (-step, false, true, 0),
        (step, false, true, 4),
        (-step, false, true, 4),
        (step + 1, false, false, 0),
        (-step - 1, false, false, 0),
        (0, true, true, 0),
        (40, true, false, 0),
    ] {
        let said = format!("{high} mm, sits: {sits}, held in tick {held}");
        let moved = old.place(id, frame, at, Quat::IDENTITY).unwrap();
        let mut c = Controller::new();
        c.add(family.clone(), moved).unwrap();
        let new = floor(high);
        let target = PreparedRebind {
            before: c.build_basis(id).unwrap(),
            triangle: new.rebind_triangle(0, moved.tri, 0).unwrap(),
        };
        if sits {
            c.bodies.get_mut(&id).unwrap().input.stance = Stance::Sit;
        }
        let ready = c.certify_rebinds(std::slice::from_ref(&target));
        assert_eq!(ready.is_ok(), taken, "{said}");
        let Ok(ready) = ready else { continue };
        c.commit_rebinds(&ready, || Ok(())).unwrap();
        assert!(c.rises_with_floor(id), "{said}");
        // The commit itself moves nobody.
        assert_eq!(c.body(id).unwrap().pose, moved.pose, "{said}");
        assert_eq!(c.body(id).unwrap().linear, Vec3::ZERO, "{said}");
        let floors = BTreeMap::from([(id, new)]);
        let (mut before, mut ticks) = (0, 0);
        for n in 1..=20 {
            let mut joint = Hold(n == held);
            let out = c.step_jointly(|_, _, _| Some(&floors), TICK, n * TICK, 1, &mut joint);
            assert!(out.refused.is_empty(), "{said}: {:?}", out.refused);
            let p = c.body(id).unwrap().pose.position;
            assert_eq!([p.x, p.z], [at.x, at.z], "{said}");
            assert!(n != held || p.y == before, "{said}: it stands");
            // Below its floor only while it rises, so one left below it is still found (`walk.body-sunk`).
            let below = high * 1000 - p.y;
            assert!(below <= 0 || c.rises_with_floor(id), "{said}: {below}");
            let by = (p.y - before).abs();
            assert!(by <= crate::mover::WITH_FLOOR * TICK / 1_000_000, "{said}");
            ticks += i64::from(by != 0);
            before = p.y;
        }
        assert_eq!(before, high * 1000, "{said}: on its floor");
        assert_eq!(c.body(id).unwrap().linear, Vec3::ZERO, "{said}: at rest");
        assert!(!c.rises_with_floor(id), "{said}: at rest");
        assert_eq!(ticks, (high.abs() + 21) / 22, "{said}");
        // One who walks uphill is not on the way to a new floor.
        let slot = c.bodies.get_mut(&id).unwrap();
        slot.moved.linear.y = 1;
        assert!(c.rises_with_floor(id), "{said}: stands");
        let slot = c.bodies.get_mut(&id).unwrap();
        slot.input.velocity = Vec3::new(1_000_000, 0, 0);
        assert!(!c.rises_with_floor(id), "{said}: walks");
    }
}

#[test]
fn current_point_certificate_keeps_motion_and_refuses_changed_admission_atomically() {
    let (id, family, surface) = fixture();
    let pc = surface.pieces()[0].clone();
    let mut far = pc.clone();
    for v in &mut far.vertices {
        v[0] -= 100_000;
    }
    for ring in &mut far.outline {
        for v in ring {
            v[0] -= 100_000;
        }
    }
    let old = Surface::new(id, vec![far, pc]);
    let moved = old
        .place(
            id,
            Frame {
                node: id,
                slot: None,
            },
            Vec3::new(1_000_000, 0, -1_000_000),
            Quat::IDENTITY,
        )
        .unwrap();
    assert_eq!(moved.piece, 1);
    let mut c = Controller::new();
    c.add(family, moved).unwrap();
    let shape = SkillShape {
        name: Name::new("souls:walk").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let driver = c.claim(id, &shape).unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let target = PreparedRebind {
        before: c.build_basis(id).unwrap(),
        triangle: surface.rebind_triangle(0, moved.tri, 0).unwrap(),
    };
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(2_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    c.set(
        id,
        driver,
        Part::Facing(Quat::from_yaw_mdeg(30_000).unwrap()),
    )
    .unwrap();
    assert_eq!(
        c.check_build(&target.before).unwrap_err().name,
        "body-change-stale"
    );
    let out = c.step(&BTreeMap::from([(id, old)]), 50_000, 50_000);
    assert!(out.refused.is_empty());
    let current = c.build_basis(id).unwrap();
    assert_ne!(
        current.moved.pose.position,
        target.before.moved.pose.position
    );
    assert_ne!(current.input.velocity, target.before.input.velocity);
    assert_ne!(current.input.facing, target.before.input.facing);
    let certified = c.certify_rebinds(std::slice::from_ref(&target)).unwrap();
    assert_eq!(certified[0].0, current);
    assert_eq!(certified[0].1.pose, current.moved.pose);
    assert_eq!(certified[0].1.linear, current.moved.linear);
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(3_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let drifted = c.build_basis(id).unwrap();
    assert_eq!(
        c.check_rebinds(&certified).unwrap_err().name,
        "edit.body-stale"
    );
    assert_eq!(c.build_basis(id).unwrap(), drifted);
    c.set(
        id,
        driver,
        Part::Velocity(current.input.velocity, current.input.mode),
    )
    .unwrap();
    assert_eq!(c.build_basis(id).unwrap(), current);
    assert_eq!(
        c.commit_rebinds(&certified, || Err::<(), _>(Refusal {
            name: "paired-refusal",
            detail: String::new()
        }))
        .unwrap_err()
        .name,
        "paired-refusal"
    );
    assert_eq!(c.build_basis(id).unwrap(), current);
    c.commit_rebinds(&certified, || Ok(())).unwrap();
    let mut rebound = current.clone();
    rebound.moved.piece = 0;
    assert_eq!(c.build_basis(id).unwrap(), rebound);
    assert_eq!(c.input(id), Some(&current.input));
    assert_eq!(current.moved.piece, 1);
    assert_eq!(certified[0].1.piece, 0);
    for change in 0..7 {
        let slot = c.bodies.get_mut(&id).unwrap();
        match change {
            0 => slot.moved.pose.position.x = 100_000_000,
            1 => slot.moved.pose.position.y += crate::ground::STEP * 1000 + 1,
            2 => slot.build.size = replica::kinds::sizes::Size::Large,
            3 => slot.moved.pose.frame.slot = Some(1),
            4 => slot.moved.pose.support = Support::Slot,
            5 => {
                slot.track = Some(Track {
                    link: None,
                    line: vec![],
                    speed: 1,
                    to: id,
                    arrive: None,
                    hold: false,
                })
            }
            _ => slot.moved.pose.frame.node = Id::new(Scope([0x66; 16]), 2).unwrap(),
        }
        let changed = c.build_basis(id).unwrap();
        let stale = c
            .certify_rebinds(std::slice::from_ref(&target))
            .unwrap_err();
        assert_eq!(stale.name, "edit.body-stale", "case {change}");
        // #8744: raised off its ground where it stands, the ground is what differs; every other case is the body.
        let said = if change == 1 {
            GROUND_CHANGED
        } else {
            BODY_MOVED
        };
        assert_eq!(stale.detail, said, "case {change}");
        assert_eq!(c.build_basis(id).unwrap(), changed);
        let slot = c.bodies.get_mut(&id).unwrap();
        slot.moved = current.moved;
        slot.build = current.build;
        slot.input = current.input.clone();
        slot.track = current.track.clone();
    }
    c.claim(
        id,
        &SkillShape {
            name: Name::new("souls:observe").unwrap(),
            claims: vec![],
            blocks: vec![],
            cancelled_by: vec![],
        },
    )
    .unwrap();
    let changed = c.build_basis(id).unwrap();
    assert_ne!(changed.claims, current.claims);
    let gone = Controller::new()
        .certify_rebinds(std::slice::from_ref(&target))
        .unwrap_err();
    assert_eq!(
        (gone.name, gone.detail.as_str()),
        ("edit.body-stale", BODY_LEFT)
    );
    assert_eq!(
        c.certify_rebinds(&[target]).unwrap_err().name,
        "edit.body-stale"
    );
    assert_eq!(c.build_basis(id).unwrap(), changed);
    for said in [BODY_LEFT, BODY_MOVED, GROUND_CHANGED] {
        assert!(said.ends_with("; next: ask again"), "{said}");
    }
}

#[test]
fn a_body_that_walked_out_of_its_prepared_triangle_is_placed_again_on_the_kept_surfaces() {
    let (id, family, surface) = fixture();
    let frame = Frame {
        node: id,
        slot: None,
    };
    let moved = surface
        .place(id, frame, Vec3::new(-50_000, 0, 0), Quat::IDENTITY)
        .unwrap();
    let mut c = Controller::new();
    c.add(family, moved).unwrap();
    let shape = SkillShape {
        name: Name::new("souls:walk").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let driver = c.claim(id, &shape).unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1_000_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let before = c.build_basis(id).unwrap();
    let kept = crate::walk::town::RebindSurfaces(BTreeMap::from([(
        (before.build.size, id),
        (surface.clone(), 0),
    )]));
    let prepared = kept.place(std::slice::from_ref(&before)).unwrap();
    assert!(matches!(
        c.certify_or_walked(&prepared).unwrap(),
        Certified::Ready(_)
    ));
    let surfaces = BTreeMap::from([(id, surface)]);
    let mut at = 0;
    while prepared[0].triangle.contains(c.body(id).unwrap()) {
        at += 50_000;
        assert!(at < 100_000_000, "the body never left its triangle");
        assert!(c.step(&surfaces, 50_000, at).refused.is_empty());
    }
    let current = c.build_basis(id).unwrap();
    assert_ne!(current.moved.tri, before.moved.tri);
    // The old certificate refuses, by its existing name; the distinct outcome only says the body walked on.
    assert!(matches!(
        c.certify_or_walked(&prepared).unwrap(),
        Certified::WalkedOn
    ));
    assert_eq!(
        c.certify_rebinds(&prepared).unwrap_err().name,
        "edit.body-stale"
    );
    assert_eq!(c.build_basis(id).unwrap(), current);
    // Placed again, as it stands now, on the same kept surfaces: no rebuild, map or search.
    let again = kept.place(std::slice::from_ref(&current)).unwrap();
    let Certified::Ready(certified) = c.certify_or_walked(&again).unwrap() else {
        panic!("the reprepared certificate holds");
    };
    c.commit_rebinds(&certified, || Ok(())).unwrap();
    let mut expected = current.clone();
    expected.moved.piece = certified[0].1.piece;
    expected.moved.tri = certified[0].1.tri;
    assert_eq!(c.build_basis(id).unwrap(), expected);
    assert_eq!(c.input(id), Some(&current.input));
    assert_eq!(c.body(id).unwrap().pose, current.moved.pose);
    assert_eq!(c.body(id).unwrap().linear, current.moved.linear);
    let x = c.body(id).unwrap().pose.position.x;
    assert!(c.step(&surfaces, 50_000, at + 50_000).refused.is_empty());
    assert!(c.body(id).unwrap().pose.position.x > x);
    // A changed admission still refuses by its existing name, never as walked on.
    c.bodies.get_mut(&id).unwrap().moved.pose.position.y += crate::ground::STEP * 1000 + 1;
    assert_eq!(
        c.certify_or_walked(&again).unwrap_err().name,
        "edit.body-stale"
    );
}

#[test]
fn prepared_topology_rebind_preserves_active_state_and_moves_on_the_next_tick() {
    let (id, family, surface) = fixture();
    let pc = surface.pieces()[0].clone();
    let mut far = pc.clone();
    for v in &mut far.vertices {
        v[0] -= 100_000;
    }
    for ring in &mut far.outline {
        for v in ring {
            v[0] -= 100_000;
        }
    }
    let old = Surface::new(id, vec![far, pc]);
    let frame = Frame {
        node: id,
        slot: None,
    };
    let moved = old.place(id, frame, Vec3::ZERO, Quat::IDENTITY).unwrap();
    assert_eq!(moved.piece, 1);
    let mut c = Controller::new();
    c.add(family, moved).unwrap();
    let shape = SkillShape {
        name: Name::new("souls:walk").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let driver = c.claim(id, &shape).unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let before = c.build_basis(id).unwrap();
    let mut after = surface
        .place(id, frame, Vec3::ZERO, Quat::IDENTITY)
        .unwrap();
    after.linear = moved.linear;
    assert_eq!(after.piece, 0);
    let prepared = vec![(before.clone(), after)];
    assert_eq!(
        c.commit_rebinds(&prepared, || Err::<(), _>(Refusal {
            name: "paired-refusal",
            detail: String::new()
        }))
        .unwrap_err()
        .name,
        "paired-refusal"
    );
    assert_eq!(c.build_basis(id).unwrap(), before);
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(2_000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let changed = c.build_basis(id).unwrap();
    assert_eq!(
        c.commit_rebinds(&prepared, || Ok(())).unwrap_err().name,
        "edit.body-stale"
    );
    assert_eq!(c.build_basis(id).unwrap(), changed);
    let current = vec![(changed.clone(), after)];
    c.commit_rebinds(&current, || Ok(())).unwrap();
    let mut expected = changed;
    expected.moved.piece = after.piece;
    expected.moved.tri = after.tri;
    assert_eq!(c.build_basis(id).unwrap(), expected);
    let out = c.step(&BTreeMap::from([(id, surface)]), 50_000, 50_000);
    assert!(out.refused.is_empty());
    assert!(!out.samples.is_empty());
    assert!(c.body(id).unwrap().pose.position.x > 0);
    c.slot_in(
        id,
        driver,
        Frame {
            node: id,
            slot: Some(1),
        },
        100_000,
    )
    .unwrap();
    let slot = c.build_basis(id).unwrap();
    let called = std::cell::Cell::new(false);
    assert_eq!(
        c.commit_rebinds(&[(slot.clone(), slot.moved)], || {
            called.set(true);
            Ok(())
        })
        .unwrap_err()
        .name,
        "edit.body-stale"
    );
    assert!(!called.get());
    assert_eq!(c.build_basis(id).unwrap(), slot);
}

/// #7427: a height change keeps the body where it is; a class or hover change is refused by name.
#[test]
fn a_height_is_admitted_alone_and_a_class_change_is_refused() {
    let (id, family, surface) = fixture();
    let frame = Frame {
        node: id,
        slot: None,
    };
    let moved = surface
        .place(id, frame, Vec3::ZERO, Quat::IDENTITY)
        .unwrap();
    let mut c = Controller::new();
    c.add(family, moved).unwrap();
    let short = Build {
        height_mm: 1_500,
        ..Build::STANDARD
    };
    c.admit_height(id, short).unwrap();
    assert_eq!(c.build(id), Some(short));
    assert_eq!(c.body(id).unwrap().height_mm, short.height_mm);
    assert_eq!(c.body(id).map(|b| b.pose), Some(moved.pose));
    for other in [
        Build {
            size: Size::Small,
            ..short
        },
        Build {
            hover_mm: 10,
            ..short
        },
        Build {
            grip_mm: Some(900),
            ..short
        },
    ] {
        let e = c.admit_height(id, other).unwrap_err();
        assert_eq!(e.name, "body-change-class");
    }
    assert_eq!(c.build(id), Some(short));
    let nobody = Id::new(id.scope(), 99).unwrap();
    assert_eq!(
        c.admit_height(nobody, short).unwrap_err().name,
        "body-unknown"
    );
}

#[test]
fn refused_and_stale_build_commits_preserve_all_controller_state() {
    let (id, family, surface) = fixture();
    let moved = surface
        .place(
            id,
            Frame {
                node: id,
                slot: None,
            },
            Vec3::ZERO,
            Quat::IDENTITY,
        )
        .unwrap();
    let mut c = Controller::new();
    c.add(family, moved).unwrap();
    let basis = c.build_basis(id).unwrap();
    let small = Build {
        size: Size::Small,
        ..Build::STANDARD
    };
    let refusal = c
        .commit_build(&basis, moved, small, || {
            Err::<(), _>(Refusal {
                name: "paired-refusal",
                detail: String::new(),
            })
        })
        .unwrap_err();
    assert_eq!(refusal.name, "paired-refusal");
    assert_eq!(c.build_basis(id).unwrap(), basis);
    let shape = SkillShape {
        name: Name::new("souls:walk").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let driver = c.claim(id, &shape).unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let current = c.build_basis(id).unwrap();
    let called = std::cell::Cell::new(false);
    assert_eq!(
        c.commit_build(&basis, moved, small, || {
            called.set(true);
            Ok(())
        })
        .unwrap_err()
        .name,
        "body-change-stale"
    );
    assert!(!called.get());
    assert_eq!(c.build_basis(id).unwrap(), current);
}

/// A body on the fixture's floor at `x` µm, its legs claimed by a walk, and the floors to step it on (P4d).
fn gliding() -> (Id, Controller, BTreeMap<Id, Surface>) {
    let (id, family, surface) = fixture();
    let body = surface
        .place(
            id,
            Frame {
                node: id,
                slot: None,
            },
            Vec3::ZERO,
            Quat::IDENTITY,
        )
        .unwrap();
    let mut c = Controller::new();
    c.add(family, body).unwrap();
    (id, c, BTreeMap::from([(id, surface)]))
}

/// Steps `c` from `from` to `to` (µs) a 50 ms tick at a time, each step's body position and orientation kept.
fn glide_ticks(
    c: &mut Controller,
    id: Id,
    floors: &BTreeMap<Id, Surface>,
    from: Micros,
    to: Micros,
) -> Vec<(Micros, Vec3, Quat)> {
    let mut out = Vec::new();
    let mut at = from;
    while at < to {
        // Stepped as the runner steps it: with the time the step brings the bodies to.
        let stepped = c.step(floors, 50_000, at + 50_000);
        assert!(stepped.refused.is_empty(), "{:?}", stepped.refused);
        let b = c.body(id).unwrap();
        out.push((at + 50_000, b.pose.position, b.pose.orientation));
        at += 50_000;
    }
    out
}

const GLIDE_TO: Vec3 = Vec3 {
    x: 0,
    y: 0,
    z: 554_000,
};

#[test]
fn an_outsider_glide_keeps_its_clock_and_the_crew_sees_its_path() {
    struct Watch {
        glide: Id,
        crew: Id,
        seen: Vec<[Vec3; 2]>,
    }
    impl Joint for Watch {
        fn crews(&mut self, _: Micros) -> Vec<(Id, Vec<Id>)> {
            vec![(self.crew, vec![self.crew])]
        }
        fn passes(&self, _: &Controller, _: [Moved; 2]) -> bool {
            false
        }
        fn admit(
            &mut self,
            _: Id,
            _: Micros,
            _: &Controller,
            path: &dyn Fn(Id) -> Option<[Moved; 2]>,
        ) -> bool {
            self.seen
                .push(path(self.glide).unwrap().map(|b| b.pose.position));
            true
        }
    }
    let (id, mut c, floors) = gliding();
    let crew = Id::new(id.scope(), 2).unwrap();
    let other = floors[&id]
        .place(
            crew,
            c.body(id).unwrap().pose.frame,
            Vec3::new(3_000_000, 0, 0),
            Quat::IDENTITY,
        )
        .unwrap();
    c.add(c.claims(id).unwrap().family().clone(), other)
        .unwrap();
    let mut watch = Watch {
        glide: id,
        crew,
        seen: vec![],
    };
    let glide = Glide {
        to: GLIDE_TO,
        from_at: 0,
        by: 600_000,
        land: None,
    };
    let via = [Vec3::new(60_000, 0, 250_000)];
    c.glide_along(id, glide, via.to_vec()).unwrap();
    let mut prev = Vec3::ZERO;
    for tick in 1..=12 {
        let at = tick * 50_000;
        let out = c.step_jointly(|_, _, _| Some(&floors), 50_000, at, 1, &mut watch);
        assert!(out.refused.is_empty());
        let expected = glide.along(Vec3::ZERO, &via, at);
        assert_eq!(c.body(id).unwrap().pose.position, expected, "at {at}");
        assert_eq!(watch.seen.last(), Some(&[prev, expected]));
        prev = expected;
    }
    assert_eq!(prev, GLIDE_TO);
    assert!(c.carried(id));
}

/// (a) A glide of 554 mm over 600 ms moves the body at most 70 mm in any one 50 ms step (the eased curve's peak
/// is 1.5 times the mean, 69.25 mm), only ever toward its end, and is exactly at it after the step at 550 ms.
#[test]
fn a_glide_is_eased_bounded_and_ends_exactly_at_its_point() {
    let (id, mut c, floors) = gliding();
    c.glide(
        id,
        Glide {
            to: GLIDE_TO,
            from_at: 0,
            by: 600_000,
            land: None,
        },
    )
    .unwrap();
    let ticks = glide_ticks(&mut c, id, &floors, 0, 800_000);
    let mut was = Vec3::ZERO;
    for (t, p, _) in &ticks {
        let d = p.z - was.z;
        assert!((0..=70_000).contains(&d), "a step of {d} µm to {t}");
        assert_eq!((p.x, p.y), (0, 0));
        was = *p;
    }
    assert_eq!(ticks[11].0, 550_000 + 50_000, "the step at 550 ms");
    assert_eq!(
        ticks[11].1, GLIDE_TO,
        "at its point after the step at 550 ms"
    );
    assert_ne!(ticks[10].1, GLIDE_TO, "not before");
    assert!(
        ticks[12..].iter().all(|(_, p, _)| *p == GLIDE_TO),
        "held there"
    );
    assert!(c.carried(id), "with no land, still the world's");
    assert_eq!(
        c.body(id).unwrap().linear,
        Vec3::ZERO,
        "standing still at its point"
    );
}

/// (b) With a land it is stood on that floor at its end and no longer carried; with none it stays carried at `to`.
#[test]
fn a_glide_with_a_land_stands_the_body_and_one_without_holds_it() {
    let (id, mut c, floors) = gliding();
    c.glide(
        id,
        Glide {
            to: GLIDE_TO,
            from_at: 0,
            by: 600_000,
            land: Some(id),
        },
    )
    .unwrap();
    glide_ticks(&mut c, id, &floors, 0, 600_000);
    assert!(!c.carried(id), "landed");
    let b = *c.body(id).unwrap();
    let placed = floors[&id]
        .place(
            id,
            Frame {
                node: id,
                slot: None,
            },
            GLIDE_TO,
            Quat::IDENTITY,
        )
        .unwrap();
    assert_eq!(b.pose, placed.pose, "stood as the floor places it");
    assert_eq!((b.piece, b.tri), (placed.piece, placed.tri));
    assert_eq!(c.input(id).unwrap().velocity, Vec3::ZERO);

    let (id, mut c, floors) = gliding();
    c.glide(
        id,
        Glide {
            to: GLIDE_TO,
            from_at: 0,
            by: 600_000,
            land: None,
        },
    )
    .unwrap();
    glide_ticks(&mut c, id, &floors, 0, 1_000_000);
    assert!(c.carried(id), "no land: still carried");
    assert_eq!(c.body(id).unwrap().pose.position, GLIDE_TO);
}

/// (c) A glide asked while one is under way replaces it, beginning where the body is.
#[test]
fn a_replacing_glide_begins_where_the_body_is() {
    let (id, mut c, floors) = gliding();
    c.glide(
        id,
        Glide {
            to: GLIDE_TO,
            from_at: 0,
            by: 600_000,
            land: None,
        },
    )
    .unwrap();
    let ticks = glide_ticks(&mut c, id, &floors, 0, 200_000);
    let mid = ticks.last().unwrap().1;
    assert!(mid.z > 0 && mid.z < GLIDE_TO.z, "part way: {mid:?}");
    c.glide(
        id,
        Glide {
            to: Vec3::ZERO,
            from_at: 200_000,
            by: 400_000,
            land: Some(id),
        },
    )
    .unwrap();
    let back = glide_ticks(&mut c, id, &floors, 200_000, 400_000);
    let mut was = mid;
    for (_, p, _) in &back {
        assert!(
            p.z <= was.z && was.z - p.z <= mid.z,
            "back from {mid:?}: {p:?}"
        );
        was = *p;
    }
    assert_eq!(back.last().unwrap().1, Vec3::ZERO);
    assert!(!c.carried(id));
}

fn owned_track(id: Id) -> Track {
    Track {
        link: None,
        line: vec![GLIDE_TO],
        speed: 100_000,
        to: id,
        arrive: None,
        hold: false,
    }
}

type TrackState = (
    Moved,
    Input,
    Option<Track>,
    Option<(Glide, Vec3)>,
    i64,
    u32,
    bool,
);

fn track_state(c: &Controller, id: Id) -> TrackState {
    let s = c.get(id).unwrap();
    (
        s.moved,
        s.input.clone(),
        s.track.clone(),
        s.glide,
        s.track_len,
        s.landing,
        s.touched,
    )
}

#[test]
fn activity_track_ownership_survives_only_owned_replacements() {
    let (id, mut c, floors) = gliding();
    let other = Id::new(Scope([0x66; 16]), 2).unwrap();
    let original = owned_track(id);
    assert!(
        c.prepare_activity_track_cancel(id, id, &floors)
            .unwrap()
            .is_none()
    );
    for replacement in [
        original.clone(),
        Track {
            speed: original.speed + 1,
            ..original.clone()
        },
    ] {
        c.carry_for_activity(id, id, original.clone()).unwrap();
        let checked = c
            .prepare_activity_track_cancel(id, id, &floors)
            .unwrap()
            .unwrap();
        c.carry_on(id, replacement).unwrap();
        c.cancel_activity_track(checked);
        assert!(c.carried(id));
        assert!(
            c.prepare_activity_track_cancel(id, id, &floors)
                .unwrap()
                .is_none()
        );
    }
    c.carry_for_activity(id, id, original.clone()).unwrap();
    assert!(
        c.prepare_activity_track_cancel(id, other, &floors)
            .unwrap()
            .is_none()
    );
    assert!(c.carry(id, original.clone()).is_err());
    assert!(
        c.carry_on(
            id,
            Track {
                link: Some(id),
                ..original.clone()
            }
        )
        .is_err()
    );
    let _prepared = c
        .prepare_activity_track_cancel(id, id, &floors)
        .unwrap()
        .unwrap();
    let before = track_state(&c, id);
    // A refused/deferred departure does not consume its preflight.
    assert_eq!(track_state(&c, id), before);
    assert_eq!(c.get(id).unwrap().track_activity, Some(id));
    c.carry_for_activity(id, other, original.clone()).unwrap();
    assert!(
        c.prepare_activity_track_cancel(id, id, &floors)
            .unwrap()
            .is_none()
    );
    let checked = c
        .prepare_activity_track_cancel(id, other, &floors)
        .unwrap()
        .unwrap();
    c.cancel_activity_track(checked);
    assert!(!c.carried(id));
    assert_eq!(c.get(id).unwrap().track_activity, None);
    c.carry(id, original).unwrap();
    assert_eq!(c.get(id).unwrap().track_activity, None);
}

#[test]
fn activity_track_cancellation_covers_two_segments_and_current_same_activity_track() {
    let (id, mut c, floors) = gliding();
    let original = owned_track(id);
    c.carry_for_activity(id, id, original.clone()).unwrap();
    c.carry_for_activity(
        id,
        id,
        Track {
            line: vec![Vec3::new(10_000, 0, 0), GLIDE_TO],
            ..original
        },
    )
    .unwrap();
    assert!(c.step(&floors, 50_000, 50_000).refused.is_empty());
    let before = track_state(&c, id);
    let checked = c
        .prepare_activity_track_cancel(id, id, &floors)
        .unwrap()
        .unwrap();
    c.cancel_activity_track(checked);
    assert_eq!(c.body(id).unwrap(), &before.0);
    assert_eq!(c.input(id).unwrap(), &before.1);
    assert!(!c.carried(id));
}

#[test]
fn activity_multipoint_cancel_keeps_exact_supported_pose() {
    let (id, mut c, floors) = gliding();
    let mut track = owned_track(id);
    track.line = (1..=60).map(|k| Vec3::new(0, 0, k * 10_000)).collect();
    c.carry_for_activity(id, id, track).unwrap();
    assert!(c.step(&floors, 1_000, 1_000).refused.is_empty());
    let before = track_state(&c, id);
    let placed = floors[&id]
        .place_built(
            id,
            before.0.pose.frame,
            before.0.pose.position,
            before.0.pose.orientation,
            c.build(id).unwrap(),
        )
        .unwrap();
    assert_eq!(placed.pose, before.0.pose);
    assert_ne!(
        placed.tri, before.0.tri,
        "exercise the actual triangle seam"
    );
    // The earlier full-body assertion incorrectly retained the stale triangle.
    // Cancellation refreshes its surface certificate while preserving every physical field.
    let expected = Moved {
        piece: placed.piece,
        tri: placed.tri,
        ..before.0
    };
    let checked = c
        .prepare_activity_track_cancel(id, id, &floors)
        .unwrap()
        .unwrap();
    c.cancel_activity_track(checked);
    assert!(!c.carried(id));
    assert_eq!(c.body(id).unwrap(), &expected);
    assert_eq!(c.input(id).unwrap(), &before.1);
}

#[test]
fn activity_cancel_does_not_consume_new_same_activity_installation() {
    for changed in [false, true] {
        let (id, mut c, floors) = gliding();
        let original = owned_track(id);
        c.carry_for_activity(id, id, original.clone()).unwrap();
        let stale = c
            .prepare_activity_track_cancel(id, id, &floors)
            .unwrap()
            .unwrap();
        let replacement = Track {
            speed: original.speed + i64::from(changed),
            ..original
        };
        c.carry_for_activity(id, id, replacement).unwrap();
        let before = track_state(&c, id);
        c.cancel_activity_track(stale);
        assert!(c.carried(id), "a newer installation keeps ownership");
        assert_eq!(track_state(&c, id), before);
        let current = c
            .prepare_activity_track_cancel(id, id, &floors)
            .unwrap()
            .unwrap();
        c.cancel_activity_track(current);
        assert!(!c.carried(id));
    }
}

#[test]
fn activity_multipoint_cancel_preserves_support_and_applicability_guards() {
    let original = |id| Track {
        line: (1..=60).map(|k| Vec3::new(0, 0, k * 10_000)).collect(),
        ..owned_track(id)
    };
    for variant in 0..8 {
        let (id, mut c, floors) = gliding();
        let mut track = original(id);
        match variant {
            0 => track.arrive = Some(GLIDE_TO),
            1 => track.line.clear(),
            2 => track.hold = true,
            3 => track.speed = 0,
            _ => {}
        }
        c.carry_for_activity(id, id, track).unwrap();
        match variant {
            4 => c.slot(id).unwrap().moved.pose.support = Support::None,
            5 => c.slot(id).unwrap().moved.pose.frame.slot = Some(1),
            6 => c.slot(id).unwrap().build.hover_mm = 1,
            _ => {}
        }
        let before = track_state(&c, id);
        let absent = BTreeMap::new();
        assert!(
            c.prepare_activity_track_cancel(id, id, if variant == 7 { &absent } else { &floors })
                .is_err(),
            "guard {variant}"
        );
        assert_eq!(track_state(&c, id), before);
    }
}

#[test]
fn activity_cancel_token_does_not_survive_body_removal() {
    let (id, mut c, floors) = gliding();
    let track = owned_track(id);
    c.carry_for_activity(id, id, track.clone()).unwrap();
    let stale = c
        .prepare_activity_track_cancel(id, id, &floors)
        .unwrap()
        .unwrap();
    let moved = *c.body(id).unwrap();
    let family = c.claims(id).unwrap().family().clone();
    assert!(c.remove(id));
    c.add(family, moved).unwrap();
    c.carry_for_activity(id, id, track).unwrap();
    let before = track_state(&c, id);
    c.cancel_activity_track(stale);
    assert_eq!(track_state(&c, id), before);
    assert!(c.carried(id));
}

#[test]
fn activity_track_generation_exhaustion_refuses_before_mutation() {
    let (id, mut c, _) = gliding();
    c.carry_for_activity(id, id, owned_track(id)).unwrap();
    c.track_generation = u64::MAX - 1;
    let before = track_state(&c, id);
    assert!(c.check_activity_track_capacity(1).is_ok());
    assert_eq!(
        c.check_activity_track_capacity(2).unwrap_err().name,
        "track-generation-exhausted"
    );
    assert_eq!(track_state(&c, id), before);
    c.track_generation = u64::MAX;
    assert_eq!(
        c.carry_for_activity(id, id, owned_track(id))
            .unwrap_err()
            .name,
        "track-generation-exhausted"
    );
    assert_eq!(track_state(&c, id), before);
}

#[test]
fn activity_track_completion_failure_and_removal_clear_ownership() {
    let (id, mut c, floors) = gliding();
    for fail in [false, true] {
        c.carry_for_activity(id, id, owned_track(id)).unwrap();
        let absent = BTreeMap::new();
        let result = c.step(if fail { &absent } else { &floors }, 20_000_000, 20_000_000);
        assert_eq!(result.refused.is_empty(), !fail);
        assert!(!c.carried(id));
        assert_eq!(c.get(id).unwrap().track_activity, None);
    }
    c.carry_for_activity(id, id, owned_track(id)).unwrap();
    let moved = *c.body(id).unwrap();
    assert!(c.remove(id));
    let (_, family, _) = fixture();
    c.add(family, moved).unwrap();
    assert_eq!(c.get(id).unwrap().track_activity, None);
    assert!(
        c.prepare_activity_track_cancel(id, id, &floors)
            .unwrap()
            .is_none()
    );
}

#[test]
fn owned_track_cancellation_keeps_pose_support_and_new_input_for_the_first_walk_tick() {
    let (id, mut c, floors) = gliding();
    let expected = owned_track(id);
    c.carry_on(id, expected.clone()).unwrap();
    assert!(c.step(&floors, 50_000, 50_000).refused.is_empty());
    let before = *c.body(id).unwrap();
    assert!(before.pose.position.z > 0);
    let driver = c
        .claim(
            id,
            &SkillShape {
                name: Name::new("souls:walk").unwrap(),
                claims: vec![Want::All(Class::Locomotion)],
                blocks: vec![],
                cancelled_by: vec![],
            },
        )
        .unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1000, 0, 0), Mode::Surface),
    )
    .unwrap();
    let input = c.input(id).unwrap().clone();
    assert!(c.cancel_owned_track(id, &expected, &floors[&id]).unwrap());
    assert_eq!(
        c.body(id).unwrap().pose,
        before.pose,
        "cancellation moves nothing and preserves physical support"
    );
    assert_eq!(c.body(id).unwrap().linear, before.linear);
    assert_eq!(
        *c.input(id).unwrap(),
        input,
        "new ordinary input stays intact"
    );
    assert!(!c.carried(id));
    assert!(c.step(&floors, 50_000, 100_000).refused.is_empty());
    let after = c.body(id).unwrap();
    assert!(
        after.pose.position.x > before.pose.position.x,
        "the first ordinary tick moves independently"
    );
    assert_eq!(
        after.pose.position.z, before.pose.position.z,
        "the old track does not advance"
    );
    assert_eq!(after.pose.support, before.pose.support);
    assert!(
        !c.cancel_owned_track(id, &expected, &floors[&id]).unwrap(),
        "completion is idempotent"
    );
}

#[test]
fn owned_track_cancellation_across_a_piece_seam_allows_the_first_walk_tick() {
    let (id, family, _) = fixture();
    let pieces = [0, 16_000].map(|x| {
        let vertices = vec![
            [x, 0, -8_000],
            [x + 16_000, 0, -8_000],
            [x + 16_000, 0, 8_000],
            [x, 0, 8_000],
        ];
        Piece {
            outline: vec![vertices.clone()],
            vertices,
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            ground: crate::gaits::Ground::Dry,
        }
    });
    let surface = Surface::new(id, pieces.into());
    let body = surface
        .place(
            id,
            Frame {
                node: id,
                slot: None,
            },
            Vec3::new(15_990_000, 0, 0),
            Quat::IDENTITY,
        )
        .unwrap();
    assert_eq!(body.piece, 0);
    let mut c = Controller::new();
    c.add(family, body).unwrap();
    let expected = Track {
        line: vec![Vec3::new(16_090_000, 0, 0)],
        speed: 400_000,
        ..owned_track(id)
    };
    c.carry_on(id, expected.clone()).unwrap();
    let floors = BTreeMap::from([(id, surface)]);
    assert!(c.step(&floors, 50_000, 50_000).refused.is_empty());
    let before = *c.body(id).unwrap();
    assert_eq!(before.pose.position.x, 16_010_000);
    assert_eq!(
        before.piece, 0,
        "the unfinished track retains its initial topology"
    );
    let driver = c
        .claim(
            id,
            &SkillShape {
                name: Name::new("souls:walk").unwrap(),
                claims: vec![Want::All(Class::Locomotion)],
                blocks: vec![],
                cancelled_by: vec![],
            },
        )
        .unwrap();
    c.set(
        id,
        driver,
        Part::Velocity(Vec3::new(1000, 0, 0), Mode::Surface),
    )
    .unwrap();
    assert!(c.cancel_owned_track(id, &expected, &floors[&id]).unwrap());
    assert_eq!(c.body(id).unwrap().pose, before.pose);
    assert!(c.step(&floors, 50_000, 100_000).refused.is_empty());
    assert!(
        c.body(id).unwrap().pose.position.x > before.pose.position.x,
        "the first ordinary tick must cross the already passed piece seam"
    );
}

#[test]
fn owned_track_cancellation_never_cancels_a_replacement_or_glide() {
    let (id, mut c, floors) = gliding();
    let expected = owned_track(id);
    for replacement in [
        Track {
            speed: expected.speed + 1,
            ..expected.clone()
        },
        Track {
            line: vec![Vec3::ZERO],
            ..expected.clone()
        },
        Track {
            to: Id::new(Scope([0x66; 16]), 2).unwrap(),
            ..expected.clone()
        },
    ] {
        c.carry_on(id, replacement).unwrap();
        // A newer owner may already have changed support and ordinary input. Check identity first.
        let slot = c.slot(id).unwrap();
        slot.moved.pose.support = Support::None;
        slot.input.velocity = Vec3::new(1000, 0, 0);
        let before = track_state(&c, id);
        assert!(!c.cancel_owned_track(id, &expected, &floors[&id]).unwrap());
        assert_eq!(track_state(&c, id), before);
    }
    let (id, mut c, floors) = gliding();
    assert!(!c.cancel_owned_track(id, &expected, &floors[&id]).unwrap());
    c.glide(
        id,
        Glide {
            to: GLIDE_TO,
            from_at: 0,
            by: 600_000,
            land: None,
        },
    )
    .unwrap();
    let before = track_state(&c, id);
    assert!(!c.cancel_owned_track(id, &expected, &floors[&id]).unwrap());
    assert_eq!(track_state(&c, id), before);
}

#[test]
fn owned_track_cancellation_refuses_invalid_expected_forms_without_mutation() {
    let (id, mut c, floors) = gliding();
    let expected = owned_track(id);
    c.carry_on(id, expected.clone()).unwrap();
    for invalid in [
        Track {
            link: Some(id),
            ..expected.clone()
        },
        Track {
            arrive: Some(GLIDE_TO),
            ..expected.clone()
        },
        Track {
            line: vec![],
            ..expected.clone()
        },
        Track {
            line: vec![Vec3::ZERO, GLIDE_TO, Vec3::ZERO],
            ..expected.clone()
        },
        Track {
            hold: true,
            ..expected.clone()
        },
        Track {
            speed: 0,
            ..expected.clone()
        },
    ] {
        let before = track_state(&c, id);
        assert_eq!(
            c.cancel_owned_track(id, &invalid, &floors[&id])
                .unwrap_err()
                .name,
            "track-cancel-invalid"
        );
        assert_eq!(track_state(&c, id), before);
    }
    let cross_frame = Track {
        to: Id::new(Scope([0x66; 16]), 2).unwrap(),
        ..expected
    };
    c.carry_on(id, cross_frame.clone()).unwrap();
    let before = track_state(&c, id);
    assert_eq!(
        c.cancel_owned_track(id, &cross_frame, &floors[&id])
            .unwrap_err()
            .name,
        "track-cancel-invalid"
    );
    assert_eq!(track_state(&c, id), before);

    let (id, mut c, floors) = gliding();
    let expected = owned_track(id);
    c.carry_on(id, expected.clone()).unwrap();
    c.slot(id).unwrap().moved.pose.support = Support::None;
    let before = track_state(&c, id);
    assert_eq!(
        c.cancel_owned_track(id, &expected, &floors[&id])
            .unwrap_err()
            .name,
        "track-cancel-invalid"
    );
    assert_eq!(track_state(&c, id), before);
}

#[test]
fn owned_track_cancellation_refuses_wrong_ground_without_snapping_or_losing_input() {
    let (id, mut c, floors) = gliding();
    let expected = owned_track(id);
    c.carry_on(id, expected.clone()).unwrap();
    c.slot(id).unwrap().input.velocity = Vec3::new(1000, 0, 0);
    let mut raised = floors[&id].pieces()[0].clone();
    for vertex in &mut raised.vertices {
        vertex[1] += 1;
    }
    for ring in &mut raised.outline {
        for vertex in ring {
            vertex[1] += 1;
        }
    }
    let other = Id::new(Scope([0x66; 16]), 2).unwrap();
    for on in [
        Surface::new(id, vec![]),
        Surface::new(other, floors[&id].pieces().iter().cloned().collect()),
        Surface::new(id, vec![raised]),
    ] {
        let before = track_state(&c, id);
        assert!(c.cancel_owned_track(id, &expected, &on).is_err());
        assert_eq!(track_state(&c, id), before);
    }
    c.slot(id).unwrap().build.hover_mm = 1;
    let before = track_state(&c, id);
    assert!(c.cancel_owned_track(id, &expected, &floors[&id]).is_err());
    assert_eq!(
        track_state(&c, id),
        before,
        "current build must preserve support too"
    );
}

/// (d) A track is refused while a glide is under way, and a glide while a track is.
#[test]
fn a_carry_is_refused_while_a_body_glides() {
    let (id, mut c, _) = gliding();
    let g = Glide {
        to: GLIDE_TO,
        from_at: 0,
        by: 600_000,
        land: None,
    };
    c.glide(id, g).unwrap();
    let track = Track {
        link: None,
        line: vec![GLIDE_TO],
        speed: 1_000_000,
        to: id,
        arrive: None,
        hold: false,
    };
    assert_eq!(
        c.carry(id, track.clone()).unwrap_err().name,
        "crossing-under-way"
    );
    assert_eq!(
        c.carry_on(id, track.clone()).unwrap_err().name,
        "crossing-under-way"
    );
    let (id, mut c, _) = gliding();
    c.carry(id, track).unwrap();
    assert_eq!(c.glide(id, g).unwrap_err().name, "crossing-under-way");
}

/// (e) Two runs of the same glide give byte-equal poses at every step.
#[test]
fn a_glide_is_the_same_every_run() {
    let run = || {
        let (id, mut c, floors) = gliding();
        c.glide(
            id,
            Glide {
                to: Vec3::new(-123_457, 0, 554_321),
                from_at: 25_000,
                by: 625_000,
                land: Some(id),
            },
        )
        .unwrap();
        glide_ticks(&mut c, id, &floors, 0, 800_000)
            .into_iter()
            .map(|(t, p, q)| format!("{t} {p:?} {q:?}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}
