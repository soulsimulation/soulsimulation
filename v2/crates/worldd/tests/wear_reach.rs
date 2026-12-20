//! #9074: a too-narrow answer names only presets whose class has a way to the goal, not every class that fits the first
//! link too narrow. On N2's test world a giant body outside the building asks to walk to its upper floor by its one stair. The
//! front door is 1,500 mm wide, the stair 1,000 mm: the door is the first link too narrow for a giant (2,720 mm with
//! its clearance), and a large body (1,120 mm) fits it but not the stair, so the large preset is never named. The
//! medium one (900 mm) has a way up, and is named first.
//!
//! In process, through the world's bodies ([`worldd::bodies::Bodies`]), as `worldd serve` answers the gateway's walk.

use replica::bodies::{Class, Family, Resource};
use replica::effects::Actor;
use replica::encode::Name;
use replica::ids::{Id, Scope};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::links::{Building, Doors, Kind};
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies};

const TICK: i64 = 50_000;

fn id(n: u64) -> Id {
    Id::new(Scope([0x90; 16]), n).unwrap()
}

fn humanoid() -> Family {
    Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: ["souls:leg-left", "souls:leg-right"]
            .into_iter()
            .map(|s| Resource {
                name: Name::new(s).unwrap(),
                class: Class::Locomotion,
                slot: None,
            })
            .collect(),
    }
}

#[test]
fn i9074_a_class_that_fits_the_door_but_not_the_stair_is_not_named() {
    let w = testworld::generate(1, 0).expect("the test world");
    let im = import_eden::load(&w.text).expect("the test world loads");
    let (ground, building, up) = (
        im.nodes["ground"],
        im.nodes["building"],
        im.nodes["building/floor-1"],
    );
    let b = Building::read(&im.tree, building).unwrap();
    let top = b
        .links
        .iter()
        .find(|l| l.kind == Kind::Stairs)
        .unwrap()
        .ends[1]
        .unwrap()
        .middle();
    let of = |n: Id| im.tree.handle(n).unwrap();
    // Outside the front door (the building's south wall, 5 m west of its middle), 6 m out, in the ground's frame.
    let outside = sim::ground::scene::xform_to(&im.tree, of(building), of(ground))
        .unwrap()
        .point(Vec3::new(-5_000_000, 0, -12_000_000))
        .unwrap();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = Town::new(im.tree, ground, Doors::new(header, im.rules, next)).unwrap();
    town.prepare_classes([Size::Medium, Size::Large, Size::Giant])
        .unwrap();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    // The goal: the point on the upper floor nearest the stair's top where a giant itself could stand (the stair's top
    // is not, for any class above standard), so each class's own route is refused for its way, never its goal.
    let to = (-40..=40i64)
        .flat_map(|i| (-40..=40i64).map(move |j| (i * 200_000, j * 200_000)))
        .filter(|&(dx, dz)| {
            town.surfaces_for(Size::Giant).unwrap()[&up]
                .place(
                    id(999),
                    Frame {
                        node: up,
                        slot: None,
                    },
                    Vec3::new(top.x + dx, 0, top.z + dz),
                    Quat::IDENTITY,
                )
                .is_ok()
        })
        .min_by_key(|(dx, dz)| dx * dx + dz * dz)
        .map(|(dx, dz)| Vec3::new(top.x + dx, 0, top.z + dz))
        .expect("a place a giant stands on upstairs");
    let body = (0..=40i64)
        .flat_map(|i| (-20..=20i64).map(move |j| (j * 500_000, -i * 500_000)))
        .find_map(|(dx, dz)| {
            town.surfaces_for(Size::Giant).unwrap()[&ground]
                .place(
                    id(1),
                    frame,
                    Vec3::new(outside.x + dx, 0, outside.z + dz),
                    Quat::IDENTITY,
                )
                .ok()
        })
        .expect("a place for a giant outside");
    let mut bodies = Bodies::new(town, TICK).unwrap();
    bodies
        .add_body_built(
            humanoid(),
            body,
            Build {
                size: Size::Giant,
                ..Build::STANDARD
            },
        )
        .unwrap();
    bodies.set_presets([
        ("bulky".to_owned(), Size::Large),
        ("slim".to_owned(), Size::Medium),
        ("plain".to_owned(), Size::Standard),
    ]);
    let walk = id(100);
    let started = bodies.start(vec![(
        walk,
        Asked {
            body: id(1),
            actor: Actor::Soul(id(1)),
            ask: Ask::Walk {
                node: up,
                point: Some(to),
                gait: None,
            },
            fallbacks: vec![],
        },
    )]);
    // Started, it is answered as it ends; refused at once, its refusal is the answer.
    let mut said = started
        .into_iter()
        .find(|(i, _)| *i == walk)
        .and_then(|(_, r)| r.err())
        .map(|e| Err(format!("{}: {}", e.name, e.detail)));
    let mut now = 0;
    while said.is_none() && now < 60_000_000 {
        now += TICK;
        let _ = bodies.start(Vec::new());
        if let Some((_, r)) = bodies.step(now).into_iter().find(|(i, _)| *i == walk) {
            said = Some(r.map_err(|name| match bodies.no_spot.get(&walk) {
                Some(s) => format!("{}: {}", s.name, s.detail),
                None => name,
            }));
        }
    }
    let said = said.expect("an answer within 60 s");
    let cb = bodies.runner.controller.body(id(1)).cloned().unwrap();
    for size in [Size::Giant, Size::Large, Size::Medium, Size::Standard] {
        let r = bodies
            .town
            .view_for_size(size)
            .map(|v| v.plan(&cb, up, to).map(|legs| legs.len()));
        println!(
            "diag {}: {:?}",
            size.name(),
            r.map(|r| r.map_err(|e| format!("{}: {}", e.name, e.detail)))
        );
    }
    let legs = bodies
        .town
        .view_for_size(Size::Standard)
        .unwrap()
        .plan(&cb, up, to)
        .unwrap();
    println!(
        "diag narrow for giant: {:?}; links {:?}",
        bodies
            .town
            .view_for_size(Size::Giant)
            .unwrap()
            .too_narrow_on(&legs),
        legs.iter().filter_map(|l| l.link).collect::<Vec<_>>()
    );
    println!("giant, to the stair's top: {said:?}");
    let e = said.expect_err("a giant cannot go in");
    for words in [
        "spot-none-free: link ",
        "link-too-narrow",
        "a giant body needs",
        "next: walk somewhere else, or wear a smaller body: wear slim or wear plain",
    ] {
        assert!(e.contains(words), "the answer says \"{words}\": {e}");
    }
    assert!(
        !e.contains("wear bulky"),
        "the large preset has no way up: {e}"
    );
}
