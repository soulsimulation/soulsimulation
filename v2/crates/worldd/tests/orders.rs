//! B7c (#3593): a queue for a dining chair from behind two others, on the failed B7b dining-row geometry with unchanged
//! Standard clearance and the real Town, planner and controller. The seven things are exact from Eden facts SHA256
//! 2f4f0221a3eacfd12241c0c7fece35311ffca417ade14faf87f8f67d6329e182, added to N2's test world.
//!
//! `cargo test -p worldd --test orders -- --nocapture` prints the head's path.
use std::collections::BTreeMap;

use import_eden::json::{self, Json};
use replica::bodies::{Class, Family, Resource};
use replica::effects::{Actor, Header, schema_hash};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::intents::{Intent, Target};
use replica::kinds::sizes::Build;
use replica::moves::Place;
use replica::pose::{ControllerInput, Frame, Mode, Quat, Support, Vec3};
use sim::controller::Controller;
use sim::links::Doors;
use sim::slots::PlaceAt;
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies};

const TICK: i64 = 50_000;
fn name(s: &str) -> Name {
    Name::new(s).unwrap()
}
fn id(n: u64) -> Id {
    Id::new(Scope([0x93; 16]), n).unwrap()
}
fn family() -> Family {
    Family {
        name: name("souls:humanoid"),
        resources: ["souls:leg-left", "souls:leg-right"]
            .into_iter()
            .map(|s| Resource {
                name: name(s),
                class: Class::Locomotion,
                slot: None,
            })
            .collect(),
    }
}
fn town() -> (Town, Id, Id) {
    town_with(None)
}
/// The town with one `more` thing in it.
fn town_with(more: Option<Json>) -> (Town, Id, Id) {
    let generated = testworld::generate(1, 0).unwrap();
    let mut facts = json::parse(&generated.text).unwrap();
    let row = json::parse(include_str!("fixtures/queue-chairs.json")).unwrap();
    let Json::Obj(fields) = &mut facts else {
        panic!("facts object")
    };
    for key in ["kinds", "things"] {
        let Json::Arr(values) = &mut fields.iter_mut().find(|(k, _)| k == key).unwrap().1 else {
            panic!("facts array")
        };
        values.extend_from_slice(row.get(key).unwrap().arr());
        values.extend(more.clone().filter(|_| key == "things"));
    }
    let mut text = String::new();
    testworld::write(&facts, &mut text);
    let im = import_eden::load(&text).unwrap();
    let (root, ground, chair) = (
        im.nodes["world"],
        im.nodes["ground"],
        im.nodes["e_3403bec8"],
    );
    let header = Header::read(
        &encode(&Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"souls/b7c/1").to_bytes()),
            ),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(vec![])),
            (7, Value::Array(vec![])),
        ])))
        .unwrap(),
    )
    .unwrap();
    let next = im.tree.to_state().next;
    (
        Town::new(im.tree, ground, Doors::new(header, im.rules, next)).unwrap(),
        ground,
        chair,
    )
}
fn queue(body: Id, chair: Id) -> Intent {
    Intent {
        actor: Actor::Soul(body),
        verb: name("souls:queue"),
        target: Some(Target::Node(chair)),
        parameters: BTreeMap::from([(1, Value::Text(name("eden:sit")))]),
        sequence: 1,
        basis: Value::Array(vec![
            Value::Bytes(vec![0; 16]),
            body.to_value(),
            Value::Uint(0),
            Value::Uint(0),
        ]),
        expiry: 180_000_000,
        resources: vec![],
        fallbacks: vec![],
        replaces: None,
        body: Some(body),
        reflex: false,
    }
}
fn ask(b: &mut Bodies, who: Id, n: u64, ask: Ask) {
    let result = b.start(vec![(
        id(n),
        Asked {
            body: who,
            actor: Actor::Soul(who),
            ask,
            fallbacks: vec![],
        },
    )]);
    assert!(result.iter().all(|(_, r)| r.is_ok()), "{result:?}");
}
fn tick(b: &mut Bodies, now: &mut i64) {
    *now += TICK;
    // As the served loop does: each tick's asks (here none) are started, committing sits and rises whose reach is back.
    let started = b.start(Vec::new());
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    let _ = b.step(*now);
}
/// The bodies whose takes the orders logged, in order.
fn takes(b: &Bodies) -> Vec<Id> {
    logged(b, sim::orders::TAKE)
}
/// The bodies of the orders' entries named `name`, in order.
fn logged(b: &Bodies, name: &str) -> Vec<Id> {
    b.orders
        .log
        .iter()
        .filter(|e| e.events.iter().flatten().any(|v| v.name.as_str() == name))
        .map(|e| e.envelope.node)
        .collect()
}

/// A1, the head: the direct approach is blocked by the rear chairs' unchanged clearance; the head reaches the stand
/// by the supported route, takes slot 1 exactly once, and the other two stay queued behind it in arrival order.
#[test]
fn b7c_obstructed_head_takes_by_supported_route() {
    obstructed_queue(1);
}

/// A1, FIFO as predecessors rise: each head rises from the chair (its stand point lies just inside the collider's
/// Standard clearance, so the rise lands on the nearest supported point) and the next in line takes the seat.
#[test]
fn b7c_obstructed_chairs_supported_route_fifo() {
    obstructed_queue(3);
}

fn obstructed_queue(heads: usize) {
    let (town, ground, chair) = town();
    let starts = [
        Vec3::new(22_900_000, 0, 8_000_000),
        Vec3::new(24_000_000, 0, 8_000_000),
        Vec3::new(25_100_000, 0, 8_000_000),
    ];
    let moved: Vec<_> = starts
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            town.surfaces[&ground]
                .place(
                    id(i as u64 + 1),
                    Frame {
                        node: ground,
                        slot: None,
                    },
                    p,
                    Quat::IDENTITY,
                )
                .unwrap()
        })
        .collect();
    // Actual entry: seat [0,470,20] mm; front stand [0,0,509] mm. Neither clearance nor reach changes.
    let stand = Vec3::new(21_900_000, 0, 5_109_000);
    let from = moved[0];
    let straight = Controller::probe(
        &town.surfaces[&ground],
        &from,
        ControllerInput {
            velocity: Vec3::new(
                stand.x - from.pose.position.x,
                0,
                stand.z - from.pose.position.z,
            ),
            mode: Mode::Surface,
        },
        1_000_000,
        0,
    )
    .unwrap();
    assert!(
        (straight.pose.position.x - stand.x).abs() + (straight.pose.position.z - stand.z).abs()
            > sim::orders::ARRIVED,
        "the original direct approach must be blocked"
    );
    let mut b = Bodies::new(town, TICK).unwrap();
    for body in moved {
        b.add_body(family(), body).unwrap();
    }
    b.add_place(PlaceAt {
        thing: chair,
        place: Place {
            slot: 1,
            height: 470_000,
            stand: [0, 489_000],
        },
        point: Vec3::new(21_900_000, 470_000, 4_620_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })
    .unwrap();
    // #8995: where the chair's free place is, the place a head's line runs to.
    let place = b.slots.way_to(chair, 1).expect("the chair's free place");
    let mut now = 0;
    for who in [id(1), id(2), id(3)] {
        worldd::orders::accept(
            &mut b,
            &queue(who, chair),
            who,
            id(100 + who.counter()),
            now,
        )
        .unwrap();
    }
    for (i, who) in [id(1), id(2), id(3)].into_iter().take(heads).enumerate() {
        let end = now + 25_000_000;
        let mut path = Vec::new();
        while now < end
            && !(b.slots.holder_in(chair, 1) == Some(who)
                && b.runner.controller.body(who).unwrap().pose.support == Support::Slot)
        {
            tick(&mut b, &mut now);
            let p = b.runner.controller.body(who).unwrap().pose.position;
            if now % 1_000_000 == 0 {
                path.push((now / 1_000_000, p.x / 1000, p.z / 1000));
            }
        }
        eprintln!("head {i}: (s, x mm, z mm) {path:?}");
        assert_eq!(b.slots.holder_in(chair, 1), Some(who), "FIFO head {i}");
        // P4e: a head the one before it stands in the way of (risen onto the stand point, still until it walks off)
        // waits at the head of the line, its order's reason logged (`souls:order-waits`), and is offered the chair
        // once the way is clear (before: its take was refused `place-way-taken` and dropped for good).
        let waits = logged(&b, sim::orders::WAITS);
        eprintln!(
            "head {i}: waited for the way, {} reasons logged",
            waits.iter().filter(|w| **w == who).count()
        );
        assert_eq!(
            b.runner.controller.body(who).unwrap().pose.support,
            Support::Slot
        );
        assert_eq!(takes(&b), [id(1), id(2), id(3)][..=i]);
        for _ in 0..20 {
            tick(&mut b, &mut now);
        }
        assert_eq!(takes(&b).len(), i + 1, "one take per head");
        if i + 1 < heads {
            ask(&mut b, who, 200 + i as u64, Ask::Rise);
            let end = now + 10_000_000;
            while now < end && b.runner.controller.body(who).unwrap().pose.support == Support::Slot
            {
                tick(&mut b, &mut now);
            }
            assert_ne!(
                b.runner.controller.body(who).unwrap().pose.support,
                Support::Slot,
                "rose {i}"
            );
            for _ in 0..40 {
                tick(&mut b, &mut now);
            }
            ask(
                &mut b,
                who,
                210 + i as u64,
                Ask::Walk {
                    node: ground,
                    point: Some(Vec3::new(18_000_000 - i as i64 * 1_500_000, 0, 7_000_000)),
                    gait: None,
                },
            );
        }
    }
    // #8853: wherever a head's wait was for a body standing still (`place-way-taken`), that body was told so by
    // `souls:make-way` in the same tick, on the head: 1 the head, 2 its order, 3 the still body, 4 the chair, and
    // (#8995) 5 until, its order's expiry, and 6 the place its line runs to, so its Soul steps off that line.
    let still: Vec<_> = b
        .orders
        .log
        .iter()
        .filter(|e| {
            e.events.iter().flatten().any(|v| {
                v.name.as_str() == sim::orders::WAITS
                    && v.fields.get(&3)
                        == Some(&replica::encode::Value::Text(
                            replica::encode::Name::new("souls:place-way-taken").unwrap(),
                        ))
            })
        })
        .map(|e| (e.envelope.node, e.envelope.at))
        .collect();
    let told: Vec<_> = b
        .orders
        .log
        .iter()
        .filter_map(|e| {
            let v = e
                .events
                .iter()
                .flatten()
                .find(|v| v.name.as_str() == sim::orders::MAKE_WAY)?;
            Some((e.envelope.node, e.envelope.at, v.fields.clone()))
        })
        .collect();
    eprintln!("#8853 heads {heads}: waits on a still body {still:?}; told {told:?}");
    assert_eq!(
        still,
        told.iter().map(|(n, at, _)| (*n, *at)).collect::<Vec<_>>(),
        "each wait on a still body tells it, and nothing else does"
    );
    for (head, _, f) in &told {
        assert_eq!(f.get(&1), Some(&head.to_value()), "1: the head");
        assert_eq!(f.get(&4), Some(&chair.to_value()), "4: the thing");
        let by = f.get(&3).expect("3: the still body");
        assert_ne!(by, &head.to_value());
        assert!(f.contains_key(&2), "2: its order");
        assert_eq!(
            f.get(&5),
            Some(&replica::encode::Value::Uint(180_000_000)),
            "5: until, the order's expiry"
        );
        let stand = replica::intents::Stand {
            on: place.0,
            at: [place.1.x, place.1.y, place.1.z],
            again: false,
            carried: false,
        };
        assert_eq!(f.get(&6), Some(&stand.to_value()), "6: the place");
    }
    if heads == 3 {
        assert!(
            !told.is_empty(),
            "a head waited on a still body and told it"
        );
    }
    if heads == 3 {
        let waits = logged(&b, sim::orders::WAITS);
        assert!(
            waits.contains(&id(3)),
            "the third head waited for the second, risen in its way: {waits:?}"
        );
    }
    if heads == 1 {
        for _ in 0..40 {
            tick(&mut b, &mut now);
        }
        assert_eq!(takes(&b), [id(1)]);
        assert!(b.orders.open(id(2)).is_some() && b.orders.open(id(3)).is_some());
        assert!(b.orders.spot(id(2)).is_some() && b.orders.spot(id(3)).is_some());
    }
}

/// A2 through the served adapter: a seat whose stand point lies off any ground has no supported way to it. The real
/// planner refuses the head's route, and its queue ends `souls:no-way` within a second: its legs are released, it
/// takes nothing, and an unrelated walker on the same ground keeps walking.
#[test]
fn b7c_planner_refused_approach_ends_no_way_and_others_walk_on() {
    let (town, ground, chair) = town();
    let at = |x: i64, z: i64, n: u64| {
        town.surfaces[&ground]
            .place(
                id(n),
                Frame {
                    node: ground,
                    slot: None,
                },
                Vec3::new(x, 0, z),
                Quat::IDENTITY,
            )
            .unwrap()
    };
    let (queuer, walker) = (at(22_900_000, 8_000_000, 1), at(18_000_000, 9_000_000, 2));
    let mut b = Bodies::new(town, TICK).unwrap();
    b.add_body(family(), queuer).unwrap();
    b.add_body(family(), walker).unwrap();
    // The chair's place with its stand point 300 m in front of the seat: past the test world's ground.
    b.add_place(PlaceAt {
        thing: chair,
        place: Place {
            slot: 1,
            height: 470_000,
            stand: [0, 300_000_000],
        },
        point: Vec3::new(21_900_000, 470_000, 4_620_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })
    .unwrap();
    let mut now = 0;
    worldd::orders::accept(&mut b, &queue(id(1), chair), id(1), id(101), now).unwrap();
    ask(
        &mut b,
        id(2),
        201,
        Ask::Walk {
            node: ground,
            point: Some(Vec3::new(14_000_000, 0, 9_000_000)),
            gait: None,
        },
    );
    let from = b.runner.controller.body(id(2)).unwrap().pose.position;
    let ended = |b: &Bodies| {
        b.orders.log.iter().find_map(|e| {
            e.events
                .iter()
                .flatten()
                .find_map(sim::orders::end_reason)
                .map(str::to_owned)
        })
    };
    while now < 1_000_000 && ended(&b).is_none() {
        tick(&mut b, &mut now);
    }
    assert_eq!(
        ended(&b).as_deref(),
        Some(sim::orders::NO_WAY),
        "at {now} µs"
    );
    assert!(b.orders.open(id(1)).is_none());
    assert!(
        b.runner
            .controller
            .claims(id(1))
            .unwrap()
            .running()
            .is_empty(),
        "the queue's legs are released"
    );
    for _ in 0..40 {
        tick(&mut b, &mut now);
    }
    assert!(takes(&b).is_empty());
    let to = b.runner.controller.body(id(2)).unwrap().pose.position;
    assert!(
        from.x - to.x > 1_000_000,
        "the walker walked on: {from:?} to {to:?}"
    );
}

/// #9691: a queue whose head is too tall for its way ends by name, and holds nobody up. A roof 1.85 m up hangs over the
/// ground before the chair. The head, 1.9 m tall, is told `souls:no-way` within a second and has not set out; the one
/// behind it, of the usual height, takes the chair. Before, the head walked up to the roof and stood there until its
/// order ran out, the chair free and the other behind it.
#[test]
fn i9691_a_head_too_tall_for_its_way_ends_no_way_and_the_next_takes_the_seat() {
    let roof = json::parse(
        r#"{"id":"e_00009691","def":"core-long-table@1","ref":"core-long-table@1","parent":null,
        "pose":[21900,0,5109,0],"world":[21900,0,5109,0],"scale_ppm":1000000,"name":"roof",
        "solids":[[0,0,1500,1500,0,1850,1950,0,0]],
        "slots":[{"n":1,"id":"top","kind":"surface","at":[0,1950,0],"yaw":0,"capacity":1}]}"#,
    )
    .unwrap();
    let (town, ground, chair) = town_with(Some(roof));
    let tall = Build {
        height_mm: 1900,
        ..Build::STANDARD
    };
    let starts = [(1, 22_900_000, tall), (2, 24_000_000, Build::STANDARD)];
    let bodies = starts.map(|(n, x, build)| {
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let at = Vec3::new(x, 0, 8_000_000);
        let body = town.surfaces[&ground]
            .place_built(id(n), frame, at, Quat::IDENTITY, build)
            .unwrap();
        (body, build)
    });
    let mut b = Bodies::new(town, TICK).unwrap();
    for (body, build) in bodies {
        b.add_body_built(family(), body, build).unwrap();
    }
    b.add_place(PlaceAt {
        thing: chair,
        place: Place {
            slot: 1,
            height: 470_000,
            stand: [0, 489_000],
        },
        point: Vec3::new(21_900_000, 470_000, 4_620_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })
    .unwrap();
    let mut now = 0;
    for who in [id(1), id(2)] {
        let order = id(100 + who.counter());
        worldd::orders::accept(&mut b, &queue(who, chair), who, order, now).unwrap();
    }
    while now < 1_000_000 && b.orders.open(id(1)).is_some() {
        tick(&mut b, &mut now);
    }
    let ended = (b.orders.log.iter())
        .filter(|e| e.envelope.node == id(1))
        .find_map(|e| {
            (e.events.iter().flatten())
                .find_map(sim::orders::end_reason)
                .map(str::to_owned)
        });
    assert_eq!(ended.as_deref(), Some(sim::orders::NO_WAY), "at {now} µs");
    let p = b.runner.controller.body(id(1)).unwrap().pose.position;
    assert!(p.z > 7_000_000, "it set out: {p:?}");
    while now < 25_000_000 && b.slots.holder_in(chair, 1).is_none() {
        tick(&mut b, &mut now);
    }
    assert_eq!(takes(&b), [id(2)], "at {now} µs");
}

/// #8871: a queue for a thing nobody can stand at to take (every place of it judged so, `Slots::set_ground`) waited for
/// good: no place of it is offered until its thing, or what stands in the way, moves. Now a queue already in its line
/// when its last place loses its ground ends `place-no-ground`, and one asked while none has ground is refused so at
/// once, with the way out, as a place asked for by name is.
#[test]
fn i8871_a_queue_for_a_thing_nobody_can_stand_at_is_told_so() {
    let (town, ground, chair) = town();
    let at = |x: i64, z: i64, n: u64| {
        town.surfaces[&ground]
            .place(
                id(n),
                Frame {
                    node: ground,
                    slot: None,
                },
                Vec3::new(x, 0, z),
                Quat::IDENTITY,
            )
            .unwrap()
    };
    let (first, second) = (at(22_900_000, 8_000_000, 1), at(23_900_000, 8_000_000, 2));
    let mut b = Bodies::new(town, TICK).unwrap();
    b.add_body(family(), first).unwrap();
    b.add_body(family(), second).unwrap();
    b.add_place(PlaceAt {
        thing: chair,
        place: Place {
            slot: 1,
            height: 470_000,
            stand: [0, 600_000],
        },
        point: Vec3::new(21_900_000, 470_000, 4_620_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })
    .unwrap();
    let mut now = 0;
    worldd::orders::accept(&mut b, &queue(id(1), chair), id(1), id(101), now).unwrap();
    assert!(b.orders.open(id(1)).is_some());
    // The clock judges that nobody can stand at it now (something was set down before it).
    assert!(b.slots.set_ground(chair, 1, false));
    let ended = |b: &Bodies| {
        b.orders.log.iter().find_map(|e| {
            e.events
                .iter()
                .flatten()
                .find_map(sim::orders::end_reason)
                .map(str::to_owned)
        })
    };
    tick(&mut b, &mut now);
    // An order's end names its reason in the world's words.
    let told = format!("souls:{}", sim::slots::PLACE_NO_GROUND);
    assert_eq!(ended(&b), Some(told));
    assert!(b.orders.open(id(1)).is_none(), "not left to wait");
    assert!(takes(&b).is_empty());

    let refused = worldd::orders::accept(&mut b, &queue(id(2), chair), id(2), id(102), now)
        .expect_err("refused at once");
    assert_eq!(refused.name, sim::slots::PLACE_NO_GROUND);
    assert!(
        refused.detail.contains("next: move the"),
        "{}",
        refused.detail
    );
    assert!(b.orders.open(id(2)).is_none());

    // Somebody can stand there again: a queue is taken as before.
    assert!(b.slots.set_ground(chair, 1, true));
    worldd::orders::accept(&mut b, &queue(id(2), chair), id(2), id(103), now).unwrap();
    assert!(b.orders.open(id(2)).is_some());
}
