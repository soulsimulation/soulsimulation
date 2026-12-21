//! The follower guard reads live activity groups and the mover's current bodies.
mod common;

use replica::pose::{ControllerInput, Frame, Mode, Quat, Vec3};
use sim::controller::Controller;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn only_a_shared_live_activity_exempts_a_pair() {
    let (mut town, nodes) = common::town(b"follower-live-groups");
    let ground = nodes["ground"];
    let (a, b, c) = (common::id(80_001), common::id(80_002), common::id(80_003));
    let p = Vec3::new(-36_000_000, 0, 30_000_000);
    let mut controller = Controller::new();
    for (id, x, z) in [(a, 0, 0), (b, 400_000, 0), (c, 0, 2_000_000)] {
        let body = town.surfaces[&ground]
            .place(
                id,
                Frame {
                    node: ground,
                    slot: None,
                },
                Vec3::new(p.x + x, 0, p.z + z),
                Quat::IDENTITY,
            )
            .unwrap();
        controller.add(common::humanoid(), body).unwrap();
    }
    let want = ControllerInput {
        velocity: Vec3::new(1_000_000, 0, 0),
        mode: Mode::Surface,
    };
    let followers = BTreeSet::from([a]);
    let first = common::id(90_001);
    let second = common::id(90_002);
    let mut groups = BTreeMap::from([
        (a, BTreeSet::from([first])),
        (b, BTreeSet::from([second])),
        (c, BTreeSet::from([second])),
    ]);
    let mut inputs = vec![(a, 1, want), (c, 2, want)];
    assert!(
        town.guard_followers(
            &controller,
            &followers,
            &groups,
            &mut inputs,
            50_000,
            (None, 0)
        )
        .is_empty()
    );
    assert!(
        inputs[0].2.velocity.x < want.velocity.x,
        "another crew is still a stranger"
    );
    assert_eq!(inputs[1].2, want, "ordinary walking inputs are untouched");
    // A body can join another activity without losing its first membership.
    groups.get_mut(&a).unwrap().insert(second);
    let mut inputs = vec![(a, 1, want)];
    assert!(
        town.guard_followers(
            &controller,
            &followers,
            &groups,
            &mut inputs,
            50_000,
            (None, 0)
        )
        .is_empty()
    );
    assert_eq!(
        inputs[0].2, want,
        "a current shared membership allows close work"
    );
    groups.get_mut(&a).unwrap().remove(&second);
    let mut inputs = vec![(a, 1, want)];
    assert!(
        town.guard_followers(
            &controller,
            &followers,
            &groups,
            &mut inputs,
            50_000,
            (None, 0)
        )
        .is_empty()
    );
    assert!(
        inputs[0].2.velocity.x < want.velocity.x,
        "leaving removes the exemption immediately"
    );
    assert_eq!(
        controller.body(a).unwrap().pose.position,
        p,
        "the guard only proposes inputs"
    );
}

/// #8406: a loaded follower honours the outsider's actual width even in the same activity,
/// while the other end of the same load can keep its grip.
#[test]
fn carrying_exempts_contact_but_not_shared_membership() {
    use replica::kinds::sizes::{Build, Size};
    use sim::host::{Carried, Runner, Staged};
    let (mut town, nodes) = common::town(b"carry-follower-room");
    let ground = nodes["ground"];
    town.prepare_classes([Size::Large]).unwrap();
    let (a, b, c) = (common::id(70_001), common::id(70_002), common::id(70_003));
    let mut runner = Runner::new(50_000);
    for (id, x, size) in [
        (a, 0, Size::Standard),
        (b, 800_000, Size::Large),
        (c, -800_000, Size::Large),
    ] {
        let build = Build {
            size,
            ..Build::STANDARD
        };
        let moved = town.surfaces_for(size).unwrap()[&ground]
            .place_built(
                id,
                Frame {
                    node: ground,
                    slot: None,
                },
                Vec3::new(-36_000_000 + x, 0, 30_000_000),
                Quat::IDENTITY,
                build,
            )
            .unwrap();
        town.set_class(id, size);
        runner
            .controller
            .add_built(common::humanoid(), moved, build)
            .unwrap();
    }
    let activity = common::id(80_000);
    runner.activity_memberships([a, b, c].map(|id| (id, BTreeSet::from([activity]))).into());
    runner.carrying(vec![Carried::new(
        common::id(80_001),
        ground,
        ([0, 0], [-800_000, 0]),
        50_000,
        0,
        Vec3::ZERO,
        vec![a, c],
    )]);
    let mut velocity = |x| {
        let mut staged = Staged::default();
        staged.controls.push((
            a,
            1,
            ControllerInput {
                velocity: Vec3::new(x, 0, 0),
                mode: Mode::Surface,
            },
        ));
        assert!(
            runner
                .guard_order_inputs(&mut town, &BTreeSet::from([a]), &mut staged)
                .is_empty()
        );
        staged.controls[0].2.velocity.x
    };
    assert!(
        velocity(1_000_000) <= 200_000,
        "only half of the remaining 20 mm"
    );
    assert_eq!(
        velocity(-1_000_000),
        -1_000_000,
        "the actual partner keeps its place"
    );
}

/// #8844: a body seated in a place its thing lists no point for (a stage's, a bench's in a world seeded from facts) is
/// where the world's entries put it. On main every follower near any such body was refused `follow.body-check`
/// ("no nearby slot") and stopped; now a follower is kept clear of it there, one far from it walks on, and with no
/// point anywhere the body is left out rather than stopping the follower.
#[test]
fn i8844_a_follower_keeps_clear_of_a_body_seated_where_the_entries_put_it() {
    use replica::bodies::{Class, SkillShape, Want};
    use replica::encode::Name;
    let (mut town, nodes) = common::town(b"follower-seated");
    let ground = nodes["ground"];
    let (a, s) = (common::id(80_011), common::id(80_012));
    let p = Vec3::new(-36_000_000, 0, 30_000_000);
    let mut controller = Controller::new();
    let on_ground = Frame {
        node: ground,
        slot: None,
    };
    for (id, x) in [(a, 0), (s, 10_000_000)] {
        let body = town.surfaces[&ground]
            .place(id, on_ground, Vec3::new(p.x + x, 0, p.z), Quat::IDENTITY)
            .unwrap();
        controller.add(common::humanoid(), body).unwrap();
    }
    // Seated in slot 1 of a node that lists no point for it.
    let seated = SkillShape {
        name: Name::new("souls:seated").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let held = controller.claim(s, &seated).expect("the legs");
    let seat = Frame {
        node: ground,
        slot: Some(1),
    };
    controller.slot_in(s, held, seat, 0).expect("into the slot");
    let want = ControllerInput {
        velocity: Vec3::new(1_000_000, 0, 0),
        mode: Mode::Surface,
    };
    let followers = BTreeSet::from([a]);
    let groups = BTreeMap::new();
    // Nothing gives the point: where the body is is not known, so it is left out, never taken to be at the node's
    // origin, and the follower is not stopped (on main, refused `follow.body-check`: it stopped).
    let mut inputs = vec![(a, 1, want)];
    let refused = town.guard_followers(
        &controller,
        &followers,
        &groups,
        &mut inputs,
        50_000,
        (None, 0),
    );
    assert!(refused.is_empty(), "no point: {refused:?}");
    assert_eq!(inputs[0].2, want, "no point: the follower walks on");
    // The entries give it, 0.4 m ahead of the follower: it is kept clear of the body there.
    let given = |at: Vec3| {
        move |_: &replica::tree::Tree, thing: replica::ids::Id, slot: u64| {
            (thing == ground && slot == 1).then_some(sim::setdown::Given { at, stand: at })
        }
    };
    let near = given(Vec3::new(p.x + 400_000, 0, p.z));
    let mut inputs = vec![(a, 1, want)];
    let refused = town.guard_followers(
        &controller,
        &followers,
        &groups,
        &mut inputs,
        50_000,
        (Some(&near), 0),
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert!(
        inputs[0].2.velocity.x < want.velocity.x,
        "kept clear of the seated body: {:?}",
        inputs[0].2
    );
    // 30 m off, it is in nobody's way.
    let far = given(Vec3::new(p.x + 30_000_000, 0, p.z));
    let mut inputs = vec![(a, 1, want)];
    let refused = town.guard_followers(
        &controller,
        &followers,
        &groups,
        &mut inputs,
        50_000,
        (Some(&far), 0),
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(inputs[0].2, want, "far off, the follower walks on");
}

/// #8844 review: one Soul on a thing away on its own course (a balloon aloft) stops no follower. The tree still has the
/// thing where it was placed, here right in the follower's way; the guard leaves its rider out (its place is not known
/// there), never failing the whole check, and the follower walks on as with nobody there. On the first #8844 fix every
/// moving follower in the world was refused `follow.body-check`, every tick.
#[test]
fn i8844_a_rider_aloft_stops_no_follower() {
    use replica::bodies::{Class, SkillShape, Want};
    use replica::encode::Name;
    use replica::rules::json::{Value as Json, parse};
    let p = Vec3::new(-36_000_000, 0, 30_000_000);
    let mut f = parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", Json::Arr(a)) => a.push(
                parse(&format!(
                    r#"{{"ref":"core-basket@1","hash":"{:064x}","name":"core:basket","form":"point","layer":"solid","door":false,"mesh":false,"slots":2}}"#,
                    0x8844
                ))
                .unwrap(),
            ),
            ("things", Json::Arr(a)) => {
                // 0.4 m ahead of the follower, on a there-and-back course between two stations 300 m off: away.
                let (x, z) = (p.x / 1000 + 400, p.z / 1000);
                a.push(
                    parse(&format!(
                        r#"{{"id":"aloft","def":"core-basket@1","ref":"core-basket@1","parent":null,"pose":[{x},0,{z},0],"world":[{x},0,{z},0],"scale_ppm":1000000,"name":"aloft","course":{{"stations":[[300000000,0,0,10000000],[400000000,0,0,10000000]],"shape":2,"speed":1000000,"t0":0,"within":1000000000}}}}"#
                    ))
                    .unwrap(),
                );
            }
            _ => {}
        }
    }
    let im = import_eden::load(&f.to_json()).expect("the world loads");
    let (mut town, nodes) = common::town_of(im, b"follower-aloft");
    let (ground, aloft) = (nodes["ground"], nodes["aloft"]);
    let (a, r) = (common::id(80_021), common::id(80_022));
    let mut controller = Controller::new();
    let on_ground = Frame {
        node: ground,
        slot: None,
    };
    for (id, x) in [(a, 0), (r, 10_000_000)] {
        let body = town.surfaces[&ground]
            .place(id, on_ground, Vec3::new(p.x + x, 0, p.z), Quat::IDENTITY)
            .unwrap();
        controller.add(common::humanoid(), body).unwrap();
    }
    let seated = SkillShape {
        name: Name::new("souls:seated").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let held = controller.claim(r, &seated).expect("the legs");
    let basket = Frame {
        node: aloft,
        slot: Some(1),
    };
    controller
        .slot_in(r, held, basket, 0)
        .expect("into the basket");
    let want = ControllerInput {
        velocity: Vec3::new(1_000_000, 0, 0),
        mode: Mode::Surface,
    };
    let followers = BTreeSet::from([a]);
    let groups = BTreeMap::new();
    // Even with the entries giving its place (at the basket's middle, so right ahead of the follower as the tree has it).
    let given = move |_: &replica::tree::Tree, thing: replica::ids::Id, slot: u64| {
        (thing == aloft && slot == 1).then_some(sim::setdown::Given {
            at: Vec3::ZERO,
            stand: Vec3::ZERO,
        })
    };
    let now = 50_000_000;
    let mut inputs = vec![(a, 1, want)];
    let refused = town.guard_followers(
        &controller,
        &followers,
        &groups,
        &mut inputs,
        50_000,
        (Some(&given), now),
    );
    assert!(
        refused.is_empty(),
        "a rider aloft fails no check: {refused:?}"
    );
    assert_eq!(
        inputs[0].2, want,
        "the follower walks on, as with nobody there"
    );
}
