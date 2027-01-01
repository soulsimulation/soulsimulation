use super::*;
use replica::apply::Replica;
use replica::edit::{Edit, Op, Ref};
use replica::effects::{
    Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest,
};
use replica::encode::encode;
use replica::world_model::Audience;

/// A large body at rest on the open ground far from the floor an edit changes, the edit prepared with it (a body of
/// a size other than the standard one is checked against every edit), and the edit's maps, handed to `then`.
fn prepared<T>(then: impl FnOnce(&mut Bodies, Id, &mut crate::buildsafe::PreparedMaps) -> T) -> T {
    let imported = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let (ground, floor) = (imported.nodes["ground"], imported.nodes["building/floor-0"]);
    let rules = imported.rules;
    let header = import_eden::header(imported.nodes["world"], &rules).unwrap();
    let version = imported.tree.next();
    let live = Replica::restored(header.clone(), imported.tree, version);
    let mut town = Town::new(
        live.tree().frozen(),
        ground,
        sim::links::Doors::new(header, rules.clone(), version),
    )
    .unwrap();
    town.prepare_classes([Size::Large]).unwrap();
    let body = Id::new(Scope([0x56; 16]), 1).unwrap();
    let build = Build {
        size: Size::Large,
        ..Build::STANDARD
    };
    let at = Vec3::new(-40_000_000, 0, 30_000_000);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let moved = town.surfaces_for(Size::Large).unwrap()[&ground]
        .place_built(body, frame, at, Quat::IDENTITY, build)
        .unwrap();
    let of = |n: Id| town.tree.handle(n).unwrap();
    let edited = sim::ground::scene::xform_to(&town.tree, of(floor), of(ground))
        .unwrap()
        .point(Vec3::ZERO)
        .unwrap();
    let apart = sim::spots::flat(at, edited);
    assert!(apart > 30_000_000, "far from the edited floor: {apart} µm");
    let mut bodies = Bodies::new(town, 50_000).unwrap();
    let legs = replica::bodies::Resource {
        name: Name::new("souls:legs").unwrap(),
        class: Class::Locomotion,
        slot: None,
    };
    let family = Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: vec![legs],
    };
    bodies.add_body_built(family, moved, build).unwrap();
    let creator = Id::new(Scope([0x95; 16]), 1).unwrap();
    let edit = Edit {
        claim: None,
        intent: Id::new(Scope([0x95; 16]), 2).unwrap(),
        actor: Actor::Creator(creator),
        planned: live.version(),
        ops: vec![Op::Set {
            node: Ref::Node(floor),
            field: import_eden::F_STAIRS,
            to: Value::Array(Vec::new()),
        }],
    };
    let world = replica::edit::World {
        creator,
        kinds: rules.kinds,
    };
    let checked = replica::edit::check(edit, &live, &world).unwrap();
    let known = sim::edit::safety::Known::of(&bodies.town);
    let planned = sim::edit::plan_on(checked, &live, &known).unwrap();
    let source = crate::buildsafe::MapBasis {
        version: live.version(),
        ground,
        stamp: Arc::clone(&bodies.form_map),
        basis: bodies.town.basis(),
    };
    let mut maps = crate::buildsafe::PreparedMaps::prepare_classes(
        &live,
        &planned,
        None,
        Minter::new(Scope([0x95; 16])),
        &[],
        &source,
        &BTreeMap::from([(body, Size::Large)]),
        &[bodies.runner.controller.build_basis(body).unwrap()],
    )
    .unwrap();
    assert_eq!(
        maps.rebinds.len(),
        1,
        "the far body is one it is checked against"
    );
    then(&mut bodies, body, &mut maps)
}

/// #10418: an edit prepared again off the clock (B12b) is bound to who is there now: one that left is looked at no
/// more, and one that came is placed on the ground the edit leaves, on a surface built for it when none was kept.
/// Before, it was refused for either, and in a crowd somebody always comes or goes.
#[test]
fn i10418_an_edit_prepared_again_is_bound_to_who_is_there_now() {
    prepared(|bodies, body, maps| {
        let there = bodies.runner.controller.build_basis(body).unwrap();
        maps.reprepare(&[]).unwrap();
        assert!(maps.rebinds.is_empty(), "nobody was there");
        drop(std::mem::take(&mut maps.surfaces));
        let now = bodies.check_map_or_walked(maps).unwrap();
        let now = now.expect("somebody is there now, and no ground was kept to place it on");
        assert!(now == [there], "the one body");
        maps.reprepare(&now).unwrap();
        assert_eq!(maps.rebinds.len(), 1);
        bodies.check_map(maps).expect("bound to who is there");
    });
}

/// #11243: the turn to who gives one something takes nobody's legs from what has them: one who stands free turns, one
/// asleep on the ground keeps its facing.
#[test]
fn i11243_one_asleep_on_the_ground_is_not_turned() {
    prepared(|bodies, body, _| {
        let toward = |z| {
            let to = Vec3::new(0, 0, z);
            sim::controller::facing_toward(Vec3::ZERO, to).unwrap()
        };
        let (south, north) = (toward(1_000_000), toward(-1_000_000));
        assert_ne!(south, north);
        turn_free(&mut bodies.runner.controller, body, south);
        let facing = |b: &Bodies| b.runner.controller.input(body).unwrap().facing;
        assert_eq!(facing(bodies), south, "it stands free");
        bodies.lie_ground(body);
        assert!(bodies.sleeping.contains_key(&body), "it lies asleep");
        // #8136: nor does what it agreed to before begin with it.
        assert!(bodies.at_own(body), "who sleeps is not free");
        turn_free(&mut bodies.runner.controller, body, north);
        assert_eq!(facing(bodies), south, "asleep it keeps its facing");
    });
}

fn begins_an_act(bodies: &mut Bodies, body: Id) {
    let wave = SkillShape {
        name: Name::new("souls:wave").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    bodies.runner.controller.claim(body, &wave).unwrap();
}

/// #10418: a body that came, or began an act, since a change was prepared is placed as it stands when the change is
/// written, on the ground kept with it: the change is not made again for it. Before, a set-down and a pick-up were.
#[test]
fn i10418_a_body_that_came_or_began_an_act_is_placed_where_it_stands_at_the_write() {
    prepared(|bodies, body, maps| {
        maps.reprepare(&[]).unwrap();
        assert!(maps.rebinds.is_empty(), "nobody was there");
        bodies.check_map(maps).expect("placed as it stands");
        assert_eq!(maps.rebinds.len(), 1, "who came");
        begins_an_act(bodies, body);
        bodies.check_map(maps).expect("placed as it is now");
        let now = bodies.runner.controller.build_basis(body).unwrap();
        assert!(maps.rebinds[0].before == now, "with the act it began");
    });
}

#[test]
fn i8744_a_far_body_that_begins_an_act_is_not_said_to_be_near() {
    let e = prepared(|bodies, body, maps| {
        bodies.check_map(maps).expect("nothing has changed yet");
        // No ground kept to place it on: it is refused, and the words are what is asked here.
        drop(std::mem::take(&mut maps.surfaces));
        begins_an_act(bodies, body);
        bodies.check_map(maps).unwrap_err()
    });
    assert_eq!(
        (e.name, e.detail.as_str()),
        (
            "edit.body-stale",
            "a body the act is checked against came, moved, or changed its size, stance or act while the act was \
             prepared; next: ask again"
        )
    );
}

/// #10418: one that left stands in nobody's way. Before, the change was refused for it, with words of its own (#8744).
#[test]
fn i10418_a_body_that_left_the_world_holds_up_no_change() {
    prepared(|bodies, body, maps| {
        bodies.check_map(maps).expect("nothing has changed yet");
        assert!(bodies.runner.controller.remove(body));
        bodies.check_map(maps).expect("it is looked at no more");
        assert!(maps.rebinds.is_empty());
    });
}

#[test]
fn k18d_actual_live_edit_and_town_install_refuse_atomically() {
    let mut imported = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    imported.rules.kinds.extend(
        replica::world_model::parse_kinds(&format!(
            "{{1: \"souls:place\", 2: \"place\", 11: [\"{}\"]}}",
            import_eden::GROUND,
        ))
        .unwrap(),
    );
    let root = imported.nodes["world"];
    let ground = imported.nodes["ground"];
    let floor = imported.nodes["building/floor-0"];
    let door = imported.nodes["door-building-narrow"];
    let rules = imported.rules;
    let header = import_eden::header(root, &rules).unwrap();
    let version = imported.tree.next();
    let mut live = Replica::restored(header.clone(), imported.tree, version);
    let town = Town::new(
        live.tree().frozen(),
        ground,
        sim::links::Doors::new(header, rules.clone(), version),
    )
    .unwrap();
    let mut bodies = Bodies::new(town, 50_000).unwrap();
    let creator = Id::new(Scope([0x95; 16]), 1).unwrap();
    let world = replica::edit::World {
        creator,
        kinds: rules.kinds,
    };
    let edit = Edit {
        claim: None,
        intent: Id::new(Scope([0x95; 16]), 2).unwrap(),
        actor: Actor::Creator(creator),
        planned: live.version(),
        ops: vec![Op::Set {
            node: Ref::Node(floor),
            field: import_eden::F_STAIRS,
            to: Value::Array(Vec::new()),
        }],
    };
    let checked = replica::edit::check(edit, &live, &world).unwrap();
    let planned =
        sim::edit::plan_on(checked, &live, &sim::edit::safety::Known::of(&bodies.town)).unwrap();
    let minter = Minter::new(Scope([0x95; 16]));
    let source = crate::buildsafe::MapBasis {
        version: live.version(),
        ground,
        stamp: Arc::clone(&bodies.form_map),
        basis: bodies.town.basis(),
    };
    let mut invalid =
        crate::buildsafe::PreparedMaps::prepare(&live, &planned, minter.clone(), &[], &source)
            .unwrap();
    let mut refused =
        crate::buildsafe::PreparedMaps::prepare(&live, &planned, minter.clone(), &[], &source)
            .unwrap();
    let mut stale =
        crate::buildsafe::PreparedMaps::prepare(&live, &planned, minter.clone(), &[], &source)
            .unwrap();
    let mut bad = (*invalid.part).clone();
    let EffectBody::Changes(changes) = &mut bad.effects[0].body else {
        unreachable!()
    };
    changes[0].change = Change::Set {
        node: Id::new(Scope([0x96; 16]), 999).unwrap(),
        field: 99,
        to: Value::Uint(1),
        by: None,
    };
    invalid.part = Arc::new(Part::read(&encode(&bad.to_value()).unwrap()).unwrap());

    // Independent runtime state changes after preparation, without changing the map's geometry identity.
    let link = replica::effects::read_id(
        &bodies
            .town
            .tree
            .node(bodies.town.tree.handle(door).unwrap())
            .unwrap()
            .fields()[&sim::ground::scene::F_OPEN_DOOR_LINK],
    )
    .unwrap();
    bodies
        .town
        .doors
        .ask(door, link, Cause::World, Actor::Creator(creator));
    bodies.town.doors.flush(&mut bodies.town.tree, 0).unwrap();
    let live_before = live.tree().to_state();
    let town_before = bodies.town.tree.to_state();
    let stamp_before = Arc::clone(&bodies.form_map);
    let called = std::cell::Cell::new(false);
    let mut reserved = minter.clone();
    assert!(
        bodies
            .commit_map(&mut invalid, || {
                called.set(true);
                sim::edit::commit(&mut live, &mut reserved, &planned, &[], 0)
            })
            .is_err()
    );
    assert!(!called.get());
    assert_eq!(live.tree().to_state(), live_before);
    assert_eq!(bodies.town.tree.to_state(), town_before);
    assert!(Arc::ptr_eq(&bodies.form_map, &stamp_before));
    assert_eq!(bodies.planner.pending(), 0);

    // A real concurrent live write changes the read stamp; the real edit's confirm refuses after staging.
    let effect = Effect {
        envelope: Envelope {
            sequence: live.version(),
            at: 0,
            cause: Cause::World,
            actor: Actor::Creator(creator),
            audience: Audience::Everyone,
            node: floor,
        },
        body: EffectBody::Changes(vec![ChangeRec {
            change: Change::Set {
                node: floor,
                field: 99,
                to: Value::Uint(1),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    sim::commit::write(&mut live, &[effect]).unwrap();
    let changed_live = live.tree().to_state();
    let mut reserved = minter.clone();
    let error = bodies
        .commit_map(&mut refused, || {
            sim::edit::commit(&mut live, &mut reserved, &planned, &[], 0)
        })
        .unwrap_err();
    assert_eq!(error.name, "edit.stale");
    assert_eq!(live.tree().to_state(), changed_live);
    assert_eq!(bodies.town.tree.to_state(), town_before);
    assert!(Arc::ptr_eq(&bodies.form_map, &stamp_before));
    assert_eq!(bodies.planner.pending(), 0);
    assert_eq!(
        bodies
            .town
            .tree
            .node(bodies.town.tree.handle(door).unwrap())
            .unwrap()
            .fields()[&sim::links::F_OPEN],
        Value::Uint(1)
    );

    bodies.form_map = Arc::new(bodies.town.versions.clone());
    let mut reserved = minter;
    let error = bodies
        .commit_map(&mut stale, || {
            sim::edit::commit(&mut live, &mut reserved, &planned, &[], 0)
        })
        .unwrap_err();
    assert_eq!(error.name, "edit.stale");
    assert_eq!(live.tree().to_state(), changed_live);
    assert_eq!(bodies.town.tree.to_state(), town_before);
    assert!(
        [&invalid, &refused, &stale]
            .iter()
            .all(|m| m.live.is_some() && m.worker.is_some()),
        "a refused commit leaves the prepared ground with its caller"
    );
    println!(
        "K18d: invalid staged part, real live edit.stale and obsolete map identity leave both trees/map/worker unchanged; independently opened door preserved"
    );
}
