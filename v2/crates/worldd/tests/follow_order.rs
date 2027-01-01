//! #7183: a Soul's own standing `souls:follow` on another body, on N2's test world with the real town, planner and
//! controller. The world, not the agent, keeps the follower on its leader: along the leader's trail on one floor, by a
//! planned walk through a doorway when the leader stands on another (a follower beside its leader too, #9121), and it
//! stops by name where it cannot go on.
//!
//! `cargo test -p worldd --test follow_order -- --nocapture` prints each case's numbers.
use std::collections::BTreeMap;
use testkit::values::name;

use replica::bodies::{Class, Family, Resource};
use replica::effects::{Actor, Header, schema_hash};
use replica::encode::{Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::intents::{Intent, Target};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::rules::json::{Value as Json, parse};
use sim::links::Doors;
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies};
use worldd::follow_walks::Walks;

const TICK: i64 = 50_000;
const M: i64 = 1_000_000;

fn id(n: u64) -> Id {
    Id::new(Scope([0x71; 16]), n).unwrap()
}
fn family() -> Family {
    let r = |n: &str, class| Resource {
        name: name(n),
        class,
        slot: None,
    };
    Family {
        name: name("souls:humanoid"),
        resources: vec![
            r("souls:leg-left", Class::Locomotion),
            r("souls:leg-right", Class::Locomotion),
            Resource {
                slot: Some(1),
                ..r("souls:hand-left", Class::Manipulator)
            },
            Resource {
                slot: Some(2),
                ..r("souls:hand-right", Class::Manipulator)
            },
        ],
    }
}

/// N2's test world: its town, the open ground and the hall's floor (the hall's front door, 2.4 m, shut, at world
/// (0, 41.85 m); its floor's frame is centred at world (0, 62 m)).
fn town() -> (Town, Id, Id) {
    town_of(&testworld::generate(1, 0).unwrap().text)
}

/// [`town`] with a thing that stands still at the middle of its open ground, made of `boxes`: each its middle's x and
/// z, its half sizes and its height, mm.
fn town_with(boxes: &[[i64; 5]]) -> (Town, Id, Id) {
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let kind = format!(
        r#"{{"ref": "core-wall@1", "hash": "{}", "name": "core:wall", "form": "point", "layer": "solid",
            "door": false, "mesh": false, "slots": 0}}"#,
        "cd".repeat(32)
    );
    let solids: Vec<String> = boxes
        .iter()
        .map(|[x, z, hx, hz, up]| format!("[{x}, {z}, {hx}, {hz}, 0, 0, {up}, 0, 0]"))
        .collect();
    let thing = format!(
        r#"{{"id": "wall", "def": "core-wall@1", "ref": "core-wall@1", "parent": null, "pose": [0, 0, 0, 0],
            "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "wall", "solids": [{}]}}"#,
        solids.join(", ")
    );
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(parse(&kind).unwrap()),
            ("things", Json::Arr(a)) => a.push(parse(&thing).unwrap()),
            _ => {}
        }
    }
    town_of(&facts.to_json())
}

fn town_of(facts: &str) -> (Town, Id, Id) {
    let im = import_eden::load(facts).unwrap();
    let (root, ground, hall) = (
        im.nodes["world"],
        im.nodes["ground"],
        im.nodes["hall/floor-0"],
    );
    let header = Header::read(
        &encode(&Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"souls/7183/1").to_bytes()),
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
        hall,
    )
}

/// A world with a leader (body 1, today's walking size) and a follower (body 2, of `size`) standing where given, each
/// on the hall's floor or the open ground.
fn world(leader: (bool, Vec3), follower: (bool, Vec3), size: Size) -> (Bodies, Id, Id) {
    let (mut town, ground, hall) = town();
    town.prepare_classes([size]).unwrap();
    let at = |on_hall: bool, p: Vec3, n: u64, size: Size| {
        let node = if on_hall { hall } else { ground };
        town.surfaces_for(size).unwrap()[&node]
            .place(id(n), Frame { node, slot: None }, p, Quat::IDENTITY)
            .unwrap()
    };
    let l = at(leader.0, leader.1, 1, Size::Standard);
    let f = at(follower.0, follower.1, 2, size);
    let mut b = Bodies::new(town, TICK).unwrap();
    b.add_body(family(), l).unwrap();
    b.add_body_built(
        family(),
        f,
        Build {
            size,
            ..Build::STANDARD
        },
    )
    .unwrap();
    (b, ground, hall)
}

fn follow(parameters: BTreeMap<u64, Value>) -> Intent {
    Intent {
        actor: Actor::Soul(id(2)),
        verb: name("souls:follow"),
        target: Some(Target::Node(id(1))),
        parameters,
        sequence: 1,
        basis: Value::Array(vec![
            Value::Bytes(vec![0; 16]),
            id(2).to_value(),
            Value::Uint(0),
            Value::Uint(0),
        ]),
        expiry: 600_000_000,
        resources: vec![],
        fallbacks: vec![],
        replaces: None,
        body: Some(id(2)),
        reflex: false,
    }
}

fn walk(b: &mut Bodies, n: u64, node: Id, to: Vec3) {
    let r = b.start(vec![(
        id(n),
        Asked {
            body: id(1),
            actor: Actor::Soul(id(1)),
            ask: Ask::Walk {
                node,
                point: Some(to),
                gait: None,
            },
            fallbacks: vec![],
        },
    )]);
    assert!(r.iter().all(|(_, r)| r.is_ok()), "{r:?}");
}

/// One tick as the served loop runs it: the asks started, the bodies stepped, then the follows kept.
fn tick(b: &mut Bodies, walks: &mut Walks, now: &mut i64, next: &mut u64) {
    *now += TICK;
    let started = b.start(Vec::new());
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    let ended = b.step(*now);
    walks.ended(&ended);
    walks.keep(
        b,
        || {
            *next += 1;
            Some(id(*next))
        },
        *now,
    );
}

fn at(b: &Bodies, body: Id) -> (Id, Vec3) {
    b.pose(body).unwrap()
}
fn apart(a: Vec3, c: Vec3) -> i64 {
    (i128::from(a.x - c.x).pow(2) + i128::from(a.z - c.z).pow(2)).isqrt() as i64
}
fn ended(b: &Bodies) -> Option<String> {
    b.orders.log.iter().find_map(|e| {
        e.events
            .iter()
            .flatten()
            .find_map(sim::orders::end_reason)
            .map(str::to_owned)
    })
}

/// A gap under the walking clearance is refused by name, and nothing starts.
#[test]
fn a_gap_under_the_walking_clearance_is_refused() {
    let (mut b, _, _) = world(
        (false, Vec3::new(0, 0, 10 * M)),
        (false, Vec3::new(0, 0, 8 * M)),
        Size::Standard,
    );
    let near = BTreeMap::from([(1, Value::Uint(200_000))]);
    let r = worldd::orders::accept(&mut b, &follow(near), id(2), id(100), 0);
    assert_eq!(r.map_err(|r| r.name), Err("order-parameter-bad"));
    assert!(b.orders.open(id(2)).is_none());
}

/// The re-aim along the trail. The follower starts 7 m behind; the leader walks a route with two turns (8 m east,
/// 8 m south, 8 m east) and stops. The follower catches up faster than the leader walks (above 2 m/s in some tick),
/// is then within 3 m of the leader at every tick while it walks (the band's bound, 2.5 m along the trail, plus the
/// turns' corners cut), never moves more than a run's 0.2 m in a tick (walked, never placed), and once the leader
/// stops, closes to the gap (1.2 m) and stands there.
#[test]
fn a_follower_catches_up_keeps_its_gap_over_turns_and_stops_with_its_leader() {
    let (mut b, ground, _) = world(
        (false, Vec3::new(0, 0, 10 * M)),
        (false, Vec3::new(0, 0, 3 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    let route = [(8 * M, 10 * M), (8 * M, 2 * M), (16 * M, 2 * M)];
    let (mut leg, mut fastest, mut worst, mut step) = (0, 0_i64, 0_i64, 0_i64);
    let mut caught = None;
    walk(&mut b, 11, ground, Vec3::new(route[0].0, 0, route[0].1));
    let mut was = at(&b, id(2)).1;
    while now < 60_000_000 {
        tick(&mut b, &mut walks, &mut now, &mut next);
        let (l, f) = (at(&b, id(1)).1, at(&b, id(2)).1);
        let moved = apart(was, f);
        was = f;
        step = step.max(moved);
        fastest = fastest.max(moved * M / TICK);
        let d = apart(l, f);
        if caught.is_none() && d <= 2_500_000 {
            caught = Some(now);
        }
        if caught.is_some() && b.moving(id(1)).is_some() {
            worst = worst.max(d);
        }
        if b.moving(id(1)).is_none() {
            leg += 1;
            if leg >= route.len() {
                break;
            }
            walk(
                &mut b,
                11 + leg as u64,
                ground,
                Vec3::new(route[leg].0, 0, route[leg].1),
            );
        }
    }
    assert_eq!(ended(&b), None, "the follow goes on");
    let caught = caught.expect("caught up");
    println!(
        "caught up at {} ms at up to {} mm/s; then within {} mm of the leader; at most {} mm a tick",
        caught / 1000,
        fastest / 1000,
        worst / 1000,
        step / 1000
    );
    assert!(
        fastest > 2_000_000,
        "caught up faster than a walk: {fastest} µm/s"
    );
    assert!(worst <= 3_000_000, "kept within its bound: {worst} µm");
    assert!(step <= 200_000, "walked, never placed: {step} µm in a tick");
    // The leader stopped: the follower closes to its gap and stands.
    for _ in 0..60 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let f0 = at(&b, id(2)).1;
    for _ in 0..20 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let (l, f) = (at(&b, id(1)).1, at(&b, id(2)).1);
    println!(
        "stopped: {} mm from the leader, {} mm moved in the last second",
        apart(l, f) / 1000,
        apart(f0, f) / 1000
    );
    assert!(apart(f0, f) <= 20_000, "it stands");
    assert!(
        (sim::orders::GAP_LEAST..=1_500_000).contains(&apart(l, f)),
        "at its gap: {} µm",
        apart(l, f)
    );
    assert!(b.orders.open(id(2)).is_some(), "still following");
}

/// #9271: what a follower's own Soul is sent of its order in a world minute, its leader walking round a square: the
/// order's record, once, at every level of its view, and none of the inputs the order writes as the follower turns and
/// changes speed. The Soul of its leader, near it, is sent none of it.
#[test]
fn a_follower_is_sent_its_orders_record_once_a_minute_and_none_of_its_inputs() {
    use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
    use replica::pose::{Pose, Support};
    use replica::views::Level;
    use replica::world_model::Audience;
    use worldd::views::subscription::{Hub, Kind, Request, Scope as Held};
    let (mut b, ground, _) = world(
        (false, Vec3::new(0, 0, 10 * M)),
        (false, Vec3::new(0, 0, 8 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    let corners = [(4 * M, 10 * M), (4 * M, 6 * M), (0, 6 * M), (0, 10 * M)];
    let mut leg = 0;
    while now < 60_000_000 {
        if b.moving(id(1)).is_none() {
            let (x, z) = corners[leg % corners.len()];
            walk(&mut b, 200 + leg as u64, ground, Vec3::new(x, 0, z));
            leg += 1;
        }
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(ended(&b), None, "the follow goes on");
    let written = |word: &str| {
        let events = b.orders.log.iter().flat_map(|e| e.events.iter().flatten());
        events.filter(|ev| ev.name.as_str() == word).count()
    };
    let (records, inputs) = (written("souls:order"), written(sim::orders::INPUT));
    let part = |effects: Vec<Value>| {
        let v = Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"9271-follow").to_bytes()),
            ),
            (2, Value::Array(effects)),
        ]));
        Part::read(&encode(&v).unwrap()).expect("a part")
    };
    let born = [id(1), id(2)].map(|node| {
        let change = Change::Create {
            node,
            kind: name(
                "souls:body@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb2",
            ),
            pose: Pose {
                frame: Frame {
                    node: ground,
                    slot: None,
                },
                position: Vec3::new(0, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: ground,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }
        .to_value()
    });
    for level in [Level::Full, Level::Sampled, Level::Outline, Level::Counts] {
        let mut hub = Hub::new();
        hub.tick(&part(born.to_vec())).unwrap();
        let subs = [id(2), id(1)].map(|n| {
            let r = Request {
                scopes: vec![Held::Follow(n)],
                level,
                budget: 1_000_000,
            };
            hub.subscribe_as(r, [n].into()).unwrap()
        });
        for e in &b.orders.log {
            hub.tick(&part(vec![e.to_value()])).unwrap();
        }
        let sent = subs.map(|s| {
            let items = hub.drain(s);
            items.iter().filter(|o| o.kind == Kind::Entry).count()
        });
        println!(
            "#9271 {level:?}: a minute's follow wrote {records} record and {inputs} inputs; sent [follower, leader] {sent:?}"
        );
        assert_eq!(sent, [1, 0], "{level:?}");
    }
    assert_eq!(records, 1);
    assert!(inputs > 20, "the order wrote inputs: {inputs}");
}

/// A doorway. The leader walks from the open ground into the hall through its front door (shut; it opens it). As the
/// leader stands on the hall's floor, the follower's follow pauses and the world walks it after the leader by the
/// town's route, through the same doorway; on the floor the trail takes over again. It ends on the hall's floor within
/// 3 m of its leader, its order open and running, never having moved more than 0.2 m in a tick on one node.
#[test]
fn a_follower_goes_through_a_doorway_after_its_leader() {
    let (mut b, _, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(2 * M, 0, 33 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    walk(&mut b, 11, hall, Vec3::new(5 * M, 0, -14 * M));
    let (mut paused, mut step) = (false, 0_i64);
    let mut was = at(&b, id(2));
    while now < 60_000_000 {
        tick(&mut b, &mut walks, &mut now, &mut next);
        paused |= b.orders.paused(id(2));
        let f = at(&b, id(2));
        if f.0 == was.0 {
            step = step.max(apart(was.1, f.1));
        }
        was = f;
        if b.moving(id(1)).is_none()
            && f.0 == hall
            && !b.orders.paused(id(2))
            && b.moving(id(2)).is_none()
        {
            break;
        }
    }
    for _ in 0..40 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let (l, f) = (at(&b, id(1)), at(&b, id(2)));
    println!(
        "through the doorway by {} ms: paused for the walk {paused}; {} mm from the leader on the hall's floor; at most {} mm a tick",
        now / 1000,
        apart(l.1, f.1) / 1000,
        step / 1000
    );
    assert_eq!(ended(&b), None, "the follow goes on");
    assert!(paused, "the world walked it through");
    assert_eq!(l.0, hall);
    assert_eq!(f.0, hall, "the follower is on the hall's floor");
    assert!(!b.orders.paused(id(2)), "the trail again");
    assert!(
        apart(l.1, f.1) <= 3_000_000,
        "near its leader: {} µm",
        apart(l.1, f.1)
    );
    assert!(step <= 200_000, "walked, never placed: {step} µm in a tick");
}

/// #9121: walking hand in hand through a doorway and back out. The follower keeps a place 0.8 m beside its leader
/// (`souls:follow` with a place beside). The leader walks from the open ground into the hall, then back out. Each time
/// the leader stands on the other floor the world walks the follower after it through the doorway, and the follower
/// takes its place beside it again there: the follow never lets go (main: `souls:follow-lost-place` once the leader is
/// through the door), the follower ends on the open ground beside its leader, and it is walked, never placed.
#[test]
fn a_follower_beside_its_leader_goes_through_a_doorway_and_back_out_with_it() {
    let (mut b, ground, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(1_200_000, 0, 36 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let beside = BTreeMap::from([(3, Value::Uint(800_000))]);
    worldd::orders::accept(&mut b, &follow(beside), id(2), id(100), now).unwrap();
    let (mut pauses, mut step) = (0_u32, 0_i64);
    for (n, (node, to)) in [
        (hall, Vec3::new(5 * M, 0, -14 * M)),
        (ground, Vec3::new(2 * M, 0, 33 * M)),
    ]
    .into_iter()
    .enumerate()
    {
        walk(&mut b, 11 + n as u64, node, to);
        let (mut was, mut paused) = (at(&b, id(2)), false);
        let start = now;
        while now < start + 60_000_000 {
            tick(&mut b, &mut walks, &mut now, &mut next);
            assert_eq!(ended(&b), None, "the follow goes on, leg {n}");
            if b.orders.paused(id(2)) && !paused {
                pauses += 1;
            }
            paused = b.orders.paused(id(2));
            let f = at(&b, id(2));
            if f.0 == was.0 {
                step = step.max(apart(was.1, f.1));
            }
            was = f;
            if b.moving(id(1)).is_none() && f.0 == node && !paused && b.moving(id(2)).is_none() {
                break;
            }
        }
        for _ in 0..40 {
            tick(&mut b, &mut walks, &mut now, &mut next);
        }
        let (l, f) = (at(&b, id(1)), at(&b, id(2)));
        println!(
            "leg {n}: by {} ms the follower is {} mm from its leader, on the leader's floor: {}",
            now / 1000,
            apart(l.1, f.1) / 1000,
            l.0 == f.0
        );
        assert_eq!(ended(&b), None, "the follow goes on, leg {n}");
        assert_eq!(l.0, node);
        assert_eq!(f.0, node, "the follower is on its leader's floor, leg {n}");
        assert!(
            apart(l.1, f.1) <= 1_500_000,
            "beside its leader, leg {n}: {} µm",
            apart(l.1, f.1)
        );
    }
    println!(
        "walked through the doorway {pauses} times; at most {} mm a tick",
        step / 1000
    );
    assert_eq!(
        pauses, 2,
        "walked after its leader through the doorway, in and out"
    );
    assert!(step <= 200_000, "walked, never placed: {step} µm in a tick");
}

/// #9121: the follower takes its place again wherever its leader stops past the doorway. The leader walks from the
/// open ground to `to` in the hall and stands; when both stand still the follower is on the hall's floor within 1.5 m
/// of it and the follow goes on. A leader that stops soon is not left with its follower at the door, and one that
/// walks far on is walked after again and again, never let go of.
fn stops_inside(to: Vec3) -> (i64, i64) {
    let (mut b, _, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(1_200_000, 0, 36 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let beside = BTreeMap::from([(3, Value::Uint(800_000))]);
    worldd::orders::accept(&mut b, &follow(beside), id(2), id(100), now).unwrap();
    walk(&mut b, 11, hall, to);
    let mut landed = None;
    while now < 120_000_000 {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "the follow goes on");
        let (l, f) = (at(&b, id(1)), at(&b, id(2)));
        if l.0 == hall && landed.is_none() {
            landed = Some(l.1);
        }
        let still = b.moving(id(1)).is_none() && b.moving(id(2)).is_none();
        if still && f.0 == hall && !b.orders.paused(id(2)) {
            break;
        }
    }
    for _ in 0..80 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let (l, f) = (at(&b, id(1)), at(&b, id(2)));
    let inside = apart(landed.expect("the leader came into the hall"), l.1);
    println!(
        "the leader stopped {} mm past the doorway; by {} ms its follower is {} mm from it",
        inside / 1000,
        now / 1000,
        apart(l.1, f.1) / 1000
    );
    assert_eq!(ended(&b), None, "the follow goes on");
    assert_eq!((l.0, f.0), (hall, hall), "both on the hall's floor");
    assert!(b.moving(id(1)).is_none(), "the leader arrived");
    assert!(!b.orders.paused(id(2)), "the follow is taken up again");
    (inside, apart(l.1, f.1))
}

#[test]
fn a_follower_beside_a_leader_that_stops_just_inside_a_doorway_comes_to_it() {
    let (inside, gap) = stops_inside(Vec3::new(2 * M, 0, -17 * M));
    assert!(
        (2 * M..=5 * M).contains(&inside),
        "about 3 m in: {inside} µm"
    );
    assert!(gap <= 1_500_000, "beside its leader: {gap} µm");
}

/// #9121: a follower beside a leader that keeps walking catches it up. The leader walks 20 m on past the doorway
/// without stopping; no later than 8 s after it came through, its follower is back beside it by its own skill, the
/// world's walk over, within a hand's reach of it (1.5 m, its place 0.8 m beside it), and stays so for as long as
/// the leader walks. (While the world still walks it after the leader it may pass within reach and fall back again:
/// that is not counted as caught up.) Before, each walk after the leader went
/// at the leader's own pace to where it had been, so the two stayed metres apart until the leader stood.
#[test]
fn a_follower_beside_a_leader_that_keeps_walking_past_a_doorway_catches_it_up() {
    let (mut b, _, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(1_200_000, 0, 36 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let beside = BTreeMap::from([(3, Value::Uint(800_000))]);
    worldd::orders::accept(&mut b, &follow(beside), id(2), id(100), now).unwrap();
    walk(&mut b, 11, hall, Vec3::new(13 * M, 0, -2 * M));
    let (mut landed, mut caught, mut worst) = (None, None, 0);
    while now < 120_000_000 && b.moving(id(1)).is_some() {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "the follow goes on");
        let (l, f) = (at(&b, id(1)), at(&b, id(2)));
        if l.0 == hall && landed.is_none() {
            landed = Some(now);
        }
        let gap = if f.0 == hall {
            apart(l.1, f.1)
        } else {
            i64::MAX
        };
        let own = !b.orders.paused(id(2)) && b.moving(id(2)).is_none();
        if caught.is_none() && gap <= 1_500_000 && landed.is_some() && own {
            caught = Some(now);
        }
        if caught.is_some() {
            worst = worst.max(gap);
        }
    }
    let landed = landed.expect("the leader came into the hall");
    let caught = caught.expect("the follower came within reach while its leader walked");
    println!(
        "the leader walked on for {} ms past the doorway; its follower was within reach {} ms after it, and at \
         most {} mm from it from then on",
        (now - landed) / 1000,
        (caught - landed) / 1000,
        worst / 1000
    );
    assert!(now - landed >= 12_000_000, "the leader walked far on");
    assert!(caught - landed <= 8_000_000, "within reach in 8 s");
    assert!(worst <= 1_500_000, "and stays so: {worst} µm");
}

/// #9121: a larger body's place beside its leader is farther off, and it is not walked after it from there. A giant
/// beside a leader of today's size comes as near as its body lets it (2.1 m between their middles) and its follow
/// is taken up again; the leader walks 1 m on four times, and each time the giant is beside it again, the follow
/// open and not paused. Read by the distance for two bodies of today's size (1.5 m), the giant at its own place was
/// out of reach: walked after its leader without end, and after three walks its follow ended `souls:follow-lost-place`.
#[test]
fn a_giant_beside_its_leader_is_within_reach_at_its_own_place() {
    let (mut b, ground, _) = world(
        (false, Vec3::new(2 * M, 0, 30 * M)),
        (false, Vec3::new(5 * M, 0, 30 * M)),
        Size::Giant,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let beside = BTreeMap::from([(3, Value::Uint(800_000))]);
    worldd::orders::accept(&mut b, &follow(beside), id(2), id(100), now).unwrap();
    for leg in 0..5_i64 {
        for _ in 0..100 {
            tick(&mut b, &mut walks, &mut now, &mut next);
            assert_eq!(ended(&b), None, "the follow goes on, leg {leg}");
        }
        let gap = apart(at(&b, id(1)).1, at(&b, id(2)).1);
        println!(
            "leg {leg}: by {} ms the giant is {} mm from its leader; paused: {}",
            now / 1000,
            gap / 1000,
            b.orders.paused(id(2))
        );
        assert!(
            !b.orders.paused(id(2)),
            "its follow is its own again, leg {leg}"
        );
        assert!(
            b.moving(id(2)).is_none(),
            "no walk of the world's is left, leg {leg}"
        );
        assert!(gap <= 2_520_000, "beside its leader, leg {leg}: {gap} µm");
        let to = Vec3::new(2 * M, 0, (30 - leg - 1) * M);
        walk(&mut b, 11 + leg as u64, ground, to);
    }
}

/// #9121: a follower held back is not let go of while it catches up. The leader stands just inside the hall's door;
/// its partner is 9 m behind on the open ground, the door between them shut. The leader walks 25 m on down the hall
/// without stopping. Its partner is walked after it, each walk ending nearer than the last, and when the leader has
/// arrived it is beside it again, the follow open all the way. (A count of every walk that ended out of reach let go
/// of it at the third: `souls:follow-lost-place`, while it was closing.)
#[test]
fn a_follower_held_back_catches_up_a_leader_that_walks_25_m_on() {
    let (mut b, _, hall) = world(
        (true, Vec3::new(2 * M, 0, -18 * M)),
        (false, Vec3::new(2 * M, 0, 33 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let beside = BTreeMap::from([(3, Value::Uint(800_000))]);
    worldd::orders::accept(&mut b, &follow(beside), id(2), id(100), now).unwrap();
    let from = at(&b, id(1)).1;
    walk(&mut b, 11, hall, Vec3::new(2 * M, 0, 7 * M));
    let (mut sent, mut paused, mut worst, mut landed) = (0, false, 0, None);
    while now < 120_000_000 {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "the follow goes on at {} ms", now / 1000);
        let (l, f) = (at(&b, id(1)), at(&b, id(2)));
        if f.0 == hall {
            landed.get_or_insert(now);
            worst = worst.max(apart(l.1, f.1));
        }
        sent += u32::from(b.orders.paused(id(2)) && !paused);
        paused = b.orders.paused(id(2));
        if b.moving(id(1)).is_none() && b.moving(id(2)).is_none() && !paused && f.0 == hall {
            break;
        }
    }
    for _ in 0..40 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let (l, f) = (at(&b, id(1)), at(&b, id(2)));
    println!(
        "the leader walked {} mm; its partner came into the hall at {:?} ms, at most {} mm behind it there; paused \
         for the world's walks {sent} time(s); by {} ms it is {} mm from its leader",
        apart(from, l.1) / 1000,
        landed.map(|t| t / 1000),
        worst / 1000,
        now / 1000,
        apart(l.1, f.1) / 1000
    );
    assert_eq!(ended(&b), None, "the follow goes on");
    assert!(apart(from, l.1) >= 24 * M, "the leader walked 25 m on");
    assert!(worst >= 4_800_000, "held back: {worst} µm behind");
    assert!(apart(l.1, f.1) <= 1_500_000, "beside its leader again");
    assert!(!b.orders.paused(id(2)), "the follow is its own again");
}

#[test]
fn a_follower_beside_a_leader_that_walks_far_on_past_a_doorway_comes_to_it() {
    let (inside, gap) = stops_inside(Vec3::new(13 * M, 0, -2 * M));
    assert!(inside >= 15 * M, "far on: {inside} µm");
    assert!(gap <= 1_500_000, "beside its leader: {gap} µm");
}

/// A way the follower cannot take. The leader is in the hall; the follower, outside, is a giant (2.6 m across), and
/// every doorway into the hall is narrower (2.4 m at most). Its walk after the leader is refused (no place for its
/// body near the leader, `souls:spot-none-free`): the follow ends by that reason, the follower stands where it was, its
/// legs free, while the leader walks on inside.
#[test]
fn a_follower_stops_by_name_at_a_way_it_cannot_take() {
    let (mut b, _, hall) = world(
        (true, Vec3::new(5 * M, 0, -14 * M)),
        (false, Vec3::new(2 * M, 0, 30 * M)),
        Size::Giant,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    let l0 = at(&b, id(1)).1;
    walk(&mut b, 11, hall, Vec3::new(5 * M, 0, -4 * M));
    while now < 60_000_000 && ended(&b).is_none() {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let why = ended(&b).expect("the follow ended");
    let stood = at(&b, id(2)).1;
    for _ in 0..40 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let (l, f) = (at(&b, id(1)), at(&b, id(2)));
    println!(
        "ended `{why}` at {} ms; the follower then moved {} mm; the leader walked {} mm",
        now / 1000,
        apart(stood, f.1) / 1000,
        apart(l0, l.1) / 1000
    );
    assert_eq!(
        why, "souls:spot-none-free",
        "no place for its body near the leader"
    );
    assert!(b.orders.open(id(2)).is_none());
    assert!(
        b.runner
            .controller
            .claims(id(2))
            .unwrap()
            .running()
            .is_empty(),
        "its legs are free"
    );
    assert_ne!(f.0, hall, "it stayed outside");
    assert!(apart(stood, f.1) <= 50_000, "it stands where it stopped");
    assert!(apart(l0, l.1) >= 2_000_000, "the leader walked on");
}

/// Runs the doorway case until the world is walking the follower after its leader; returns the world's walk.
fn walking_after(b: &mut Bodies, walks: &mut Walks, now: &mut i64, next: &mut u64, hall: Id) -> Id {
    walk(b, 11, hall, Vec3::new(5 * M, 0, -14 * M));
    while *now < 30_000_000 {
        tick(b, walks, now, next);
        if b.orders.paused(id(2))
            && let Some(w) = b.moving(id(2))
        {
            return w;
        }
    }
    panic!("never walked after its leader");
}

/// While the world walks the follower after its leader, the follower's own walk ends the follow `souls:order-displaced`
/// and goes on as its own: the world's walk never takes its legs back.
#[test]
fn a_follower_walking_after_its_leader_that_walks_on_its_own_stops_following() {
    let (mut b, ground, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(2 * M, 0, 33 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    let theirs = walking_after(&mut b, &mut walks, &mut now, &mut next, hall);
    let own = b.start(vec![(
        id(50),
        Asked {
            body: id(2),
            actor: Actor::Soul(id(2)),
            ask: Ask::Walk {
                node: ground,
                point: Some(Vec3::new(10 * M, 0, 30 * M)),
                gait: None,
            },
            fallbacks: vec![],
        },
    )]);
    assert!(own.iter().all(|(_, r)| r.is_ok()), "{own:?}");
    for _ in 0..10 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(ended(&b).as_deref(), Some(sim::orders::DISPLACED));
    assert!(b.orders.open(id(2)).is_none());
    assert_eq!(
        b.moving(id(2)),
        Some(id(50)),
        "its own walk goes on, not the world's {theirs:?}"
    );
}

/// A `stop` (a cancel of the order) while the world walks the follower after its leader ends the follow
/// `souls:order-cancelled` and stops the world's walk where the follower is.
#[test]
fn a_follow_cancelled_while_walking_after_its_leader_stops_the_walk() {
    let (mut b, _, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(2 * M, 0, 33 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    walking_after(&mut b, &mut walks, &mut now, &mut next, hall);
    let mut cancel = follow(BTreeMap::new());
    cancel.verb = name("souls:cancel");
    cancel.target = None;
    cancel.sequence = 2;
    cancel.replaces = Some(1);
    worldd::orders::accept(&mut b, &cancel, id(2), id(101), now).unwrap();
    for _ in 0..4 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(ended(&b).as_deref(), Some(sim::orders::CANCELLED));
    assert_eq!(b.moving(id(2)), None, "the world's walk stopped");
    let f0 = at(&b, id(2)).1;
    for _ in 0..20 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert!(apart(f0, at(&b, id(2)).1) <= 20_000, "it stands");
}

/// A leader that goes in through the hall's door, out again and back in, before its follower has caught it up: each
/// walk after it reaches the node it was sent to, so none counts against the follow, and the follow stays open through
/// every crossing (a walk ended short of its node with no reason is what is bounded, not a leader that keeps going).
#[test]
fn a_follower_stays_on_a_leader_that_crosses_one_doorway_after_another() {
    let (mut b, ground, hall) = world(
        (false, Vec3::new(2 * M, 0, 36 * M)),
        (false, Vec3::new(2 * M, 0, 33 * M)),
        Size::Standard,
    );
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    let legs = [
        (hall, Vec3::new(0, 0, -12 * M)),
        (ground, Vec3::new(-3 * M, 0, 36 * M)),
        (hall, Vec3::new(2 * M, 0, -10 * M)),
        (ground, Vec3::new(3 * M, 0, 34 * M)),
    ];
    let (mut leg, mut theirs) = (0, std::collections::BTreeSet::new());
    let mut crossed = 0;
    let mut was = at(&b, id(1)).0;
    while now < 240_000_000 {
        if b.moving(id(1)).is_none() && leg < legs.len() {
            walk(&mut b, 20 + leg as u64, legs[leg].0, legs[leg].1);
            leg += 1;
        }
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "the follow goes on at {} ms", now / 1000);
        if b.orders.paused(id(2))
            && let Some(w) = b.moving(id(2))
        {
            theirs.insert(w);
        }
        let l = at(&b, id(1)).0;
        crossed += usize::from(l != was);
        was = l;
        if leg == legs.len()
            && b.moving(id(1)).is_none()
            && at(&b, id(2)).0 == l
            && !b.orders.paused(id(2))
            && b.moving(id(2)).is_none()
        {
            break;
        }
    }
    for _ in 0..40 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let (l, f) = (at(&b, id(1)), at(&b, id(2)));
    println!(
        "after {crossed} crossings by {} ms: {} walks after the leader; {} mm from it",
        now / 1000,
        theirs.len(),
        apart(l.1, f.1) / 1000
    );
    assert_eq!(ended(&b), None, "the follow goes on");
    assert!(
        crossed >= 4,
        "the leader crossed the doorway {crossed} times"
    );
    assert!(
        theirs.len() >= 2,
        "walked after it more than once: {theirs:?}"
    );
    assert_eq!((l.0, f.0), (ground, ground));
    assert!(!b.orders.paused(id(2)), "the trail again");
    assert!(
        apart(l.1, f.1) <= 3_000_000,
        "near its leader: {} µm",
        apart(l.1, f.1)
    );
}

// --- #12134: a thing stands between a follower and its leader ----------------------------------------------------

/// A table, 1.8 m by 0.9 m and 0.75 m high, its middle at (0, 7.5 m) of the open ground.
const TABLE: [i64; 5] = [0, 7_500, 900, 450, 750];
/// A fence 1.5 m high along z 7.5 m, 12 m long, with a way through it 1.2 m wide at x 3 m.
const FENCE: [[i64; 5]; 2] = [
    [-1_800, 7_500, 4_200, 40, 1_500],
    [4_800, 7_500, 1_200, 40, 1_500],
];
/// A fence 1.5 m high round the ground 2.5 m to each side of (0, 10 m), all of it shut.
const SHUT: [[i64; 5]; 4] = [
    [0, 7_500, 2_540, 40, 1_500],
    [0, 12_500, 2_540, 40, 1_500],
    [-2_500, 10_000, 40, 2_540, 1_500],
    [2_500, 10_000, 40, 2_540, 1_500],
];
/// [`SHUT`] with a way in at the middle of its near side, 0.4 m wide: narrower than a body.
const NARROW: [[i64; 5]; 5] = [
    [-1_370, 7_500, 1_170, 40, 1_500],
    [1_370, 7_500, 1_170, 40, 1_500],
    [0, 12_500, 2_540, 40, 1_500],
    [-2_500, 10_000, 40, 2_540, 1_500],
    [2_500, 10_000, 40, 2_540, 1_500],
];

/// A world with `boxes` ([`town_with`]), a leader standing at the first of `at` on its open ground and one follower at
/// each of the others, bodies 1, 2 and on, each follower with its own standing follow of the leader.
fn parted(boxes: &[[i64; 5]], at: &[Vec3]) -> (Bodies, Id) {
    let (town, ground, _) = town_with(boxes);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let placed: Vec<_> = (1..)
        .zip(at)
        .map(|(n, p)| {
            town.surfaces[&ground]
                .place(id(n), frame, *p, Quat::IDENTITY)
                .unwrap()
        })
        .collect();
    let mut b = Bodies::new(town, TICK).unwrap();
    for p in placed {
        b.add_body(family(), p).unwrap();
    }
    for n in 2..=at.len() as u64 {
        own_follow(&mut b, n, 100 + n, 0);
    }
    (b, ground)
}

/// Body `n` sends its own standing follow of body 1, as intent `order`, at `now`; one it has is replaced.
fn own_follow(b: &mut Bodies, n: u64, order: u64, now: i64) {
    let own = Intent {
        actor: Actor::Soul(id(n)),
        body: Some(id(n)),
        basis: Value::Array(vec![
            Value::Bytes(vec![0; 16]),
            id(n).to_value(),
            Value::Uint(0),
            Value::Uint(0),
        ]),
        ..follow(BTreeMap::new())
    };
    worldd::orders::accept(b, &own, id(n), id(order), now).unwrap();
}

/// `boxes` between a leader at (0, 10 m) and its followers, the leader standing for `stands` µs, then walking to
/// `on` and standing there. Each follower comes to its gap while its leader stands, by its own walk, stands there, and
/// goes on with its leader to its gap again; no follow ends. Returns each follower's track while its leader stood.
fn round(case: &str, boxes: &[[i64; 5]], from: &[Vec3], stands: i64, on: Vec3) -> Vec<Vec<Vec3>> {
    let mut at_first = vec![Vec3::new(0, 0, 10 * M)];
    at_first.extend(from);
    let followers: Vec<Id> = (2..=at_first.len() as u64).map(id).collect();
    let (mut b, ground) = parted(boxes, &at_first);
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let mut tracks: Vec<Vec<Vec3>> = from.iter().map(|p| vec![*p]).collect();
    while now < stands {
        tick(&mut b, &mut walks, &mut now, &mut next);
        for (track, f) in tracks.iter_mut().zip(&followers) {
            let p = at(&b, *f).1;
            let step = apart(track[track.len() - 1], p);
            assert!(step <= 200_000, "walked, never placed: {step} µm in a tick");
            track.push(p);
        }
        assert_eq!(ended(&b), None, "{case}: it follows at {} ms", now / 1000);
    }
    let gaps = |b: &Bodies| -> Vec<i64> {
        let l = at(b, id(1)).1;
        (followers.iter().map(|f| apart(l, at(b, *f).1))).collect()
    };
    println!(
        "#12134 {case}: its leader standing, {:?} µm from it",
        gaps(&b)
    );
    for gap in gaps(&b) {
        assert!(gap <= 1_500_000, "{case}: at its gap: {gap} µm");
    }
    walk(&mut b, 11, ground, on);
    while now < stands + 60_000_000 && b.moving(id(1)).is_some() {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "{case}: it follows at {} ms", now / 1000);
    }
    assert!(apart(at(&b, id(1)).1, on) <= 100_000, "the leader arrived");
    for _ in 0..200 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    println!(
        "#12134 {case}: its leader gone on, {:?} µm from it",
        gaps(&b)
    );
    assert_eq!(ended(&b), None, "{case}: it still follows");
    for (gap, f) in gaps(&b).into_iter().zip(&followers) {
        assert!(gap <= 1_500_000, "{case}: at its gap again: {gap} µm");
        assert!(b.orders.open(*f).is_some_and(|_| !b.orders.paused(*f)));
        assert_eq!(b.moving(*f), None, "{case}: the follow is its own again");
    }
    tracks
}

/// #12134: a table between a follower and a leader who stands. The follower walks round the table to its gap within
/// the 8 s its leader stands there, and goes on with it afterwards. Before, it pushed against the table for 3.5 s and
/// its follow ended `souls:no-way`.
#[test]
fn i12134_a_follower_goes_round_a_table_to_a_leader_who_stands() {
    let tracks = round(
        "a table",
        &[TABLE],
        &[Vec3::new(0, 0, 5 * M)],
        8 * M,
        Vec3::new(9 * M, 0, 4 * M),
    );
    // Round it, and by no more than a body needs: never farther aside than 2 m from the table's end.
    let widest = tracks[0].iter().map(|p| p.x.abs()).max().unwrap();
    assert!((900_000..2_900_000).contains(&widest), "{widest} µm aside");
}

/// #12134: a fence between them with a way through it. The follower goes through that way to its gap.
#[test]
fn i12134_a_follower_goes_through_a_fence_where_it_is_open() {
    let tracks = round(
        "a fence",
        &FENCE,
        &[Vec3::new(0, 0, 5 * M)],
        12 * M,
        Vec3::new(-6 * M, 0, 12 * M),
    );
    let through = (tracks[0].windows(2))
        .find(|w| w[0].z < 7_500_000 && w[1].z >= 7_500_000)
        .expect("it came past the fence")[1];
    assert!(
        (2_400_000..3_600_000).contains(&through.x),
        "through the way: {through:?}"
    );
}

/// #12134: two followers of one leader, a table between. Both come round to their gap and neither stands in the
/// other.
#[test]
fn i12134_two_followers_of_one_leader_both_come_round_a_table() {
    let from = [Vec3::new(-400_000, 0, 5 * M), Vec3::new(400_000, 0, 4 * M)];
    let tracks = round(
        "two followers",
        &[TABLE],
        &from,
        12 * M,
        Vec3::new(9 * M, 0, 4 * M),
    );
    let [a, b] = [0, 1].map(|n| tracks[n][tracks[n].len() - 1]);
    assert!(apart(a, b) >= 500_000, "beside each other: {a:?}, {b:?}");
}

/// #12134, #7183: a leader there is no way to: fenced in all round, or behind a gap narrower than its follower. The
/// follow ends `souls:no-way`, the follower standing where the fence held it, its legs free; its leader is not touched.
#[test]
fn i12134_a_follower_of_a_leader_it_cannot_reach_ends_by_name() {
    for (case, boxes) in [("shut in", &SHUT[..]), ("a gap too narrow", &NARROW[..])] {
        let leader = Vec3::new(0, 0, 10 * M);
        let (mut b, _) = parted(boxes, &[leader, Vec3::new(0, 0, 5 * M)]);
        let mut walks = Walks::default();
        let (mut now, mut next) = (0, 1_000);
        while now < 30 * M && ended(&b).is_none() {
            tick(&mut b, &mut walks, &mut now, &mut next);
        }
        let why = ended(&b).unwrap_or_else(|| panic!("{case}: it ends"));
        let stood = at(&b, id(2)).1;
        println!(
            "#12134 {case}: ended `{why}` at {} ms, at {stood:?}",
            now / 1000
        );
        assert_eq!(why, sim::orders::NO_WAY, "{case}");
        assert!(now <= 10 * M, "{case}: told in time: {} ms", now / 1000);
        for _ in 0..40 {
            tick(&mut b, &mut walks, &mut now, &mut next);
        }
        assert!(b.orders.open(id(2)).is_none());
        let claims = b.runner.controller.claims(id(2)).unwrap();
        assert!(claims.running().is_empty(), "{case}: its legs are free");
        let f = at(&b, id(2)).1;
        assert!(apart(stood, f) <= 50_000, "{case}: it stands");
        assert!((7_000_000..7_400_000).contains(&f.z), "{case}: {f:?}");
        assert_eq!(at(&b, id(1)).1, leader, "{case}: its leader stands");
    }
}

/// #12134: a leader deep in a crowd that stands close all round it, the ground free. The follower comes to the crowd's
/// edge and waits there, standing, for as long as its leader stands (a minute): that is no end of its follow.
#[test]
fn i12134_a_follower_waits_at_the_edge_of_a_standing_crowd() {
    let leader = Vec3::new(0, 0, 10 * M);
    let (mut b, ground) = parted(&[], &[leader, Vec3::new(0, 0, 4 * M)]);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let mut n = 40;
    for (r, count) in [(3_000_000.0, 32), (3_600_000.0, 38)] {
        for i in 0..count {
            let a = f64::from(i) * std::f64::consts::TAU / f64::from(count);
            let p = Vec3::new((a.sin() * r) as i64, 0, 10 * M + (a.cos() * r) as i64);
            let placed = b.town.surfaces[&ground]
                .place(id(n), frame, p, Quat::IDENTITY)
                .unwrap();
            b.add_body(family(), placed).unwrap();
            n += 1;
        }
    }
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let mut there = None;
    while now < 60 * M {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "it follows at {} ms", now / 1000);
        if now == 40 * M {
            there = Some(at(&b, id(2)).1);
        }
    }
    let stood = at(&b, id(2)).1;
    let gap = apart(stood, leader);
    println!("#12134 a standing crowd: {gap} µm from its leader after a minute");
    assert!(
        (3_600_000..4_600_000).contains(&gap),
        "at its edge: {gap} µm"
    );
    assert!(
        there.is_some_and(|p| apart(p, stood) <= 50_000),
        "it stands"
    );
}

/// #12134: a leader fenced in all round, and a follower that asks again while its follow still runs, after two of the
/// three tries that end one. The new follow has its whole try: it ends as long after it was sent as a follow begun where
/// it stands does, not at its first hold.
#[test]
fn i12134_a_follow_sent_in_place_of_another_has_its_whole_try() {
    // How long a follow lasts whose follower was sent a new one at `again`, from when its last one was sent.
    let lasts = |again: Option<i64>| -> i64 {
        let at_first = [Vec3::new(0, 0, 10 * M), Vec3::new(0, 0, 7_100_000)];
        let (mut b, _) = parted(&SHUT, &at_first);
        let mut walks = Walks::default();
        let (mut now, mut next, mut sent) = (0, 1_000, 0);
        let over =
            |b: &Bodies, order: u64| b.orders.open(id(2)).is_none_or(|o| o.intent != id(order));
        while again.is_some_and(|t| now < t) {
            tick(&mut b, &mut walks, &mut now, &mut next);
            assert!(!over(&b, 102), "the first runs at {} ms", now / 1000);
        }
        let order = if again.is_some() { 500 } else { 102 };
        if again.is_some() {
            own_follow(&mut b, 2, order, now);
            sent = now;
        }
        while now < sent + 30 * M && !over(&b, order) {
            tick(&mut b, &mut walks, &mut now, &mut next);
        }
        now - sent
    };
    let whole = lasts(None);
    let second = lasts(Some(whole - 500_000));
    println!(
        "#12134 shut in, from the fence: a follow lasts {} ms, one sent in its place {} ms",
        whole / 1000,
        second / 1000
    );
    assert!((5 * M..=10 * M).contains(&whole), "{whole} µs");
    assert!((second - whole).abs() <= 500_000, "{second} of {whole} µs");
}

/// #12134: a leader on the other side of the table, nearer than the follow's bound (2.5 m). The follower may wait
/// where it is: standing, not walking against the table, for as long as its leader stands (20 s), and it takes the
/// walk up when its leader goes on.
#[test]
fn i12134_a_follower_across_a_table_waits_and_goes_on_with_its_leader() {
    let near = Vec3::new(0, 0, 8_300_000);
    let (mut b, ground) = parted(&[TABLE], &[near, Vec3::new(0, 0, 6_700_000)]);
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    while now < 20 * M {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert_eq!(ended(&b), None, "it follows at {} ms", now / 1000);
    }
    let gap = apart(near, at(&b, id(2)).1);
    println!("#12134 across a table: {gap} µm from its leader after 20 s");
    assert!(gap <= 2_500_000, "within its bound: {gap} µm");
    let mut events = b.orders.log.iter().flat_map(|e| e.events.iter().flatten());
    let last = events.rfind(|ev| ev.name.as_str() == sim::orders::INPUT);
    assert_eq!(
        last.and_then(|ev| ev.fields.get(&2)),
        Some(&Value::Array(vec![Value::Uint(0); 3])),
        "it stands, and does not walk against the table"
    );
    walk(&mut b, 11, ground, Vec3::new(-M, 0, 20 * M));
    while now < 60 * M && b.moving(id(1)).is_some() {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    for _ in 0..200 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(ended(&b), None, "it still follows");
    let gap = apart(at(&b, id(1)).1, at(&b, id(2)).1);
    assert!(gap <= 1_500_000, "at its gap again: {gap} µm");
}

/// A bench's place on the open ground, its seat 470 mm up and the point one stands at to sit 450 mm before it.
fn bench(ground: Id, x: i64, z: i64) -> sim::slots::PlaceAt {
    sim::slots::PlaceAt {
        thing: id(50),
        place: replica::moves::Place {
            slot: 1,
            height: 470_000,
            stand: [0, 450_000],
        },
        point: Vec3::new(x, 470_000, z),
        facing: Quat::IDENTITY,
        yaw: 0,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
    }
}

/// The leader sits down on a bench 2 m from where it stands; then, with it seated, the follower `far` away from it is
/// told to follow. What the world does in 60 s: how far the follower ends from where its leader's feet are, the most
/// it moved in a tick, and how the follow ended, if it did.
fn follows_one_who_sits(far: i64) -> (Bodies, Walks, i64, u64, i64) {
    let (mut b, ground, _) = world(
        (false, Vec3::new(0, 0, 10 * M)),
        (false, Vec3::new(far, 0, 10 * M)),
        Size::Standard,
    );
    b.add_place(bench(ground, 0, 8 * M)).unwrap();
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    walk(&mut b, 11, ground, Vec3::new(0, 0, 8_450_000));
    while b.moving(id(1)).is_some() {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    let r = b.start(vec![(
        id(12),
        Asked {
            body: id(1),
            actor: Actor::Soul(id(1)),
            ask: Ask::Sit { thing: id(50) },
            fallbacks: vec![],
        },
    )]);
    assert!(r.iter().all(|(_, r)| r.is_ok()), "{r:?}");
    for _ in 0..100 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(b.slots.held_by(id(1)), Some(id(50)), "the leader sits");
    worldd::orders::accept(&mut b, &follow(BTreeMap::new()), id(2), id(100), now).unwrap();
    let mut most = 0;
    for _ in 0..1_200 {
        let was = at(&b, id(2)).1;
        tick(&mut b, &mut walks, &mut now, &mut next);
        most = most.max(apart(was, at(&b, id(2)).1));
    }
    (b, walks, now, next, most)
}

/// Told to follow somebody who sits 30 m off, a Soul walks up to them and stands by them, at its gap; it is not left
/// standing where it was, "following". When they get up and walk on it goes after them.
#[test]
fn a_follower_walks_up_to_a_leader_who_sits_and_goes_on_when_they_get_up() {
    let (mut b, mut walks, mut now, mut next, most) = follows_one_who_sits(30 * M);
    let feet = Vec3::new(0, 0, 8_450_000);
    let gap = apart(at(&b, id(2)).1, feet);
    println!(
        "{} mm from the one who sits, {} mm the most in a tick",
        gap / 1000,
        most / 1000
    );
    assert_eq!(ended(&b), None, "the follow goes on");
    assert!(
        (sim::orders::GAP_LEAST..=2_500_000).contains(&gap),
        "by them: {gap} µm"
    );
    assert!(most <= 200_000, "it walked there: {most} µm in a tick");
    let stood = at(&b, id(2)).1;
    for _ in 0..200 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert!(apart(stood, at(&b, id(2)).1) <= 20_000, "it stands there");
    let up = b.start(vec![(
        id(14),
        Asked {
            body: id(1),
            actor: Actor::Soul(id(1)),
            ask: Ask::Rise,
            fallbacks: vec![],
        },
    )]);
    assert!(up.iter().all(|(_, r)| r.is_ok()), "{up:?}");
    for _ in 0..80 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(b.slots.held_by(id(1)), None, "the leader is up");
    let ground = at(&b, id(2)).0;
    walk(&mut b, 13, ground, Vec3::new(-12 * M, 0, 12 * M));
    while b.moving(id(1)).is_some() || at(&b, id(1)).1.x > -11 * M {
        tick(&mut b, &mut walks, &mut now, &mut next);
        assert!(now < 400_000_000, "the leader gets up and walks there");
    }
    for _ in 0..80 {
        tick(&mut b, &mut walks, &mut now, &mut next);
    }
    assert_eq!(ended(&b), None, "still following");
    let gap = apart(at(&b, id(1)).1, at(&b, id(2)).1);
    assert!(gap <= 2_500_000, "after them: {gap} µm");
}

/// One who already stands by a leader who sits stays where it is.
#[test]
fn a_follower_near_a_leader_who_sits_stays_where_it_stands() {
    let (b, _, _, _, most) = follows_one_who_sits(1_800_000);
    assert_eq!(ended(&b), None, "the follow goes on");
    assert!(most <= 20_000, "it did not walk about: {most} µm in a tick");
}

/// A leader in the last place of a slot of several, 6 m from its first: who stands by them stays there, and who comes
/// from afar comes to them, not to the first place. So where one stands (a dance floor) and where one sits (a long
/// bench).
#[test]
fn a_follower_comes_to_the_place_its_leader_is_in_of_several() {
    use sim::controller::Stance;
    let last = Vec3::new(6 * M, 0, 0);
    let mut wrong = Vec::new();
    for (stance, height, before) in [(Stance::Stand, 0, 0), (Stance::Sit, 470_000, 450_000)] {
        // Where the leader's feet are, or would be as it gets up.
        let feet = Vec3::new(last.x, 0, 10 * M + before);
        for off in [1_300_000, 20 * M] {
            let (mut b, ground, _) = world(
                (false, feet),
                (false, Vec3::new(feet.x + off, 0, feet.z)),
                Size::Standard,
            );
            let mut several = bench(ground, 0, 10 * M);
            several.place.height = height;
            several.place.stand = [0, before];
            several.point.y = height;
            several.more = vec![Vec3::new(3 * M, 0, 0), last];
            b.add_place(several).unwrap();
            let (c, seat) = (&mut b.runner.controller, (id(50), Some(1)));
            let held = b.slots.restore(c, id(1), seat, Some(last), None, stance, 0);
            assert!(matches!(held, Ok(None)), "{held:?}");
            assert_eq!(b.slots.spot_of(id(1)), Some((id(50), 1, 2)));
            let mut walks = Walks::default();
            let (mut now, mut next) = (0, 1_000);
            let ask = follow(BTreeMap::new());
            worldd::orders::accept(&mut b, &ask, id(2), id(100), now).unwrap();
            let from = at(&b, id(2)).1;
            for _ in 0..1_200 {
                tick(&mut b, &mut walks, &mut now, &mut next);
            }
            let (gap, moved) = (apart(at(&b, id(2)).1, feet), apart(at(&b, id(2)).1, from));
            println!(
                "{stance:?}, from {} mm: {} mm from its leader, {} mm from where it was",
                off / 1000,
                gap / 1000,
                moved / 1000
            );
            let near = (sim::orders::GAP_LEAST..=2_500_000).contains(&gap);
            if ended(&b).is_some() || !near || (off < 2 * M && moved > 20_000) {
                wrong.push((stance, off, gap, moved, ended(&b)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Ticks `b` `n` times with each of `asks` sent at its tick; the nearest any two bodies on one floor came, µm.
fn nearest_over(
    (b, walks): (&mut Bodies, &mut Walks),
    (now, next): (&mut i64, &mut u64),
    n: u64,
    mut asks: Vec<(u64, Id, Asked)>,
) -> i64 {
    let mut nearest = i64::MAX;
    for t in 0..n {
        while let Some(k) = asks.iter().position(|(at, ..)| *at == t) {
            let (_, intent, asked) = asks.remove(k);
            let r = b.start(vec![(intent, asked)]);
            assert!(r.iter().all(|(_, r)| r.is_ok()), "{r:?}");
        }
        tick(b, walks, now, next);
        let all: Vec<(Id, Vec3)> = b.runner.controller.ids().map(|i| at(b, i)).collect();
        for (i, p) in all.iter().enumerate() {
            for q in all[i + 1..].iter().filter(|q| q.0 == p.0) {
                nearest = nearest.min(apart(p.1, q.1));
            }
        }
    }
    nearest
}

fn asks(body: u64, ask: Ask) -> Asked {
    Asked {
        body: id(body),
        actor: Actor::Soul(id(body)),
        ask,
        fallbacks: vec![],
    }
}

/// Nobody is inside another: two bodies' room on the ground, less a millimetre of rounding.
const ROOM: i64 = sim::orders::GAP_LEAST - 1_000;

/// #12300: who gets up with followers in front of it, whether they came in behind it or from 14 m off once it sat, one
/// or six: nobody goes through or into another, it is up at once, and they go on with it. Before, a follower walked at
/// the place as the world moved its leader off it, and they passed through each other, 26 to 293 mm apart.
#[test]
fn i12300_who_gets_up_before_its_followers_goes_through_nobody() {
    let feet = Vec3::new(0, 0, 8_450_000);
    for far in [false, true] {
        for (dx, dz) in [(0, 1000), (300, 954), (707, 707), (-954, 300)] {
            for n in [1, 3, 6] {
                let out = |d: i64, side: i64| {
                    let on = |a: i64, b: i64| (a * d + b * side) / 1000;
                    Vec3::new(on(dx, dz), 0, feet.z + on(dz, -dx))
                };
                let mut from = vec![if far { feet } else { out(8 * M, 0) }];
                for k in 0..n {
                    let side = if n > 1 { (k % 3 - 1) * 700_000 } else { 0 };
                    let d = if far { 14 * M } else { 9_300_000 };
                    from.push(out(d + k / 3 * 700_000, side));
                }
                let (mut b, ground) = parted(&[], &from);
                b.add_place(bench(ground, 0, 8 * M)).unwrap();
                let mut walks = Walks::default();
                let (mut now, mut next) = (0, 1_000);
                if !far {
                    walk(&mut b, 11, ground, feet);
                    while b.moving(id(1)).is_some() || now < M {
                        tick(&mut b, &mut walks, &mut now, &mut next);
                    }
                }
                let sit = (0, id(12), asks(1, Ask::Sit { thing: id(50) }));
                let w = (&mut b, &mut walks);
                let sits = nearest_over(w, (&mut now, &mut next), 600, vec![sit]);
                let case = format!("{n} from ({dx}, {dz}), far {far}");
                assert_eq!(b.slots.held_by(id(1)), Some(id(50)), "{case}: it sits");
                let up = vec![(0, id(14), asks(1, Ask::Rise))];
                let w = (&mut b, &mut walks);
                let ups = nearest_over(w, (&mut now, &mut next), 40, up);
                assert_eq!(b.slots.held_by(id(1)), None, "{case}: up in 2 s");
                let on = Ask::Walk {
                    node: ground,
                    point: Some(Vec3::new(-15 * M, 0, 16 * M)),
                    gait: None,
                };
                let w = (&mut b, &mut walks);
                let goes = vec![(360, id(15), asks(1, on))];
                let after = nearest_over(w, (&mut now, &mut next), 1_200, goes);
                println!("#12300 {case}: nearest {sits} sitting, {ups} up, {after} after, µm");
                assert!(sits.min(ups).min(after) >= ROOM, "{case}");
                assert_eq!(ended(&b), None, "{case}: still followed");
                for f in 2..=from.len() as u64 {
                    let gap = apart(at(&b, id(1)).1, at(&b, id(f)).1);
                    assert!(gap <= 3_000_000, "{case}: {f} is with it: {gap} µm");
                }
            }
        }
    }
}

/// #12300: the same for who follows nobody: somebody walks to the seat's way out, or across it, and the sitter gets up at any
/// tick of that walk.
#[test]
fn i12300_who_gets_up_as_somebody_walks_by_goes_through_nobody() {
    for (from, to) in [((6, 9), (-6, 9)), ((0, 16), (0, 9)), ((5, 14), (-5, 4))] {
        let mut nearest = i64::MAX;
        for late in (0..90).step_by(2) {
            let at_first = [
                Vec3::new(0, 0, 8_450_000),
                Vec3::new(from.0 * M, 0, from.1 * M),
            ];
            let (mut b, ground) = parted(&[], &at_first);
            worldd::orders::end(&mut b, id(2), "souls:order-cancelled", 0);
            b.add_place(bench(ground, 0, 8 * M)).unwrap();
            let mut walks = Walks::default();
            let (mut now, mut next) = (0, 1_000);
            let by = Ask::Walk {
                node: ground,
                point: Some(Vec3::new(to.0 * M, 0, to.1 * M)),
                gait: None,
            };
            let all = vec![
                (0, id(12), asks(1, Ask::Sit { thing: id(50) })),
                (60, id(13), asks(2, by)),
                (60 + late, id(14), asks(1, Ask::Rise)),
            ];
            let w = (&mut b, &mut walks);
            nearest = nearest.min(nearest_over(w, (&mut now, &mut next), 460, all));
            assert_eq!(b.slots.held_by(id(1)), None, "up, asked at tick {late}");
        }
        println!("#12300 {from:?} to {to:?}: nearest {nearest} µm");
        assert!(nearest >= ROOM, "{from:?} to {to:?}: {nearest} µm");
    }
}

/// #12300: people stand all round the way out of a seat, as close as they may: its sitter is up in 2 s all the same, on a free
/// place or beside one of them, through nobody; and four round a table all get up in one tick.
#[test]
fn i12300_shut_in_by_a_crowd_or_round_a_table_everybody_gets_up() {
    let feet = Vec3::new(0, 0, 8_450_000);
    for r in [350, 450, 600, 900] {
        let round = [0, 400, 800, 1200, 1571, 1942, 2342, 2742, 3142].map(|a: i64| {
            let (s, c) = (a as f64 / 1000.0).sin_cos();
            Vec3::new(
                (c * r as f64 * 1e3) as i64,
                0,
                feet.z + (s * r as f64 * 1e3) as i64,
            )
        });
        let mut stand = vec![feet];
        for p in round {
            if stand[1..]
                .iter()
                .all(|q| apart(*q, p) >= sim::orders::GAP_LEAST)
            {
                stand.push(p);
            }
        }
        let (mut b, ground) = parted(&[], &stand);
        for n in 2..=stand.len() as u64 {
            worldd::orders::end(&mut b, id(n), "souls:order-cancelled", 0);
        }
        b.add_place(bench(ground, 0, 8 * M)).unwrap();
        let mut walks = Walks::default();
        let (mut now, mut next) = (0, 1_000);
        let all = vec![
            (0, id(12), asks(1, Ask::Sit { thing: id(50) })),
            (80, id(14), asks(1, Ask::Rise)),
        ];
        let w = (&mut b, &mut walks);
        let nearest = nearest_over(w, (&mut now, &mut next), 120, all);
        let (_, p) = at(&b, id(1));
        println!(
            "#12300 shut in by {} at {r} mm: nearest {nearest} µm, up at {p:?}",
            stand.len() - 1
        );
        assert_eq!(b.slots.held_by(id(1)), None, "up, people {r} mm off");
        assert!(nearest >= ROOM, "{r} mm: {nearest} µm");
    }
    let z = 10 * M;
    let chairs = [
        (0, z + 700_000, 0),
        (700_000, z, 90_000),
        (0, z - 700_000, 180_000),
        (-700_000, z, 270_000),
    ];
    let turn = |y| Quat::from_yaw_mdeg(y).unwrap();
    let stand = chairs.map(|(x, z, y)| {
        let d = turn(y).rotate(Vec3::new(0, 0, 450_000)).unwrap();
        Vec3::new(x + d.x, 0, z + d.z)
    });
    let (mut b, ground) = parted(&[[0, 10_000, 300, 300, 750]], &stand);
    let mut all = Vec::new();
    for (n, (x, z, y)) in (1..).zip(chairs) {
        if n > 1 {
            worldd::orders::end(&mut b, id(n), "souls:order-cancelled", 0);
        }
        b.add_place(sim::slots::PlaceAt {
            thing: id(50 + n),
            facing: turn(y),
            ..bench(ground, x, z)
        })
        .unwrap();
        all.push((0, id(20 + n), asks(n, Ask::Sit { thing: id(50 + n) })));
        all.push((80, id(30 + n), asks(n, Ask::Rise)));
    }
    let mut walks = Walks::default();
    let (mut now, mut next) = (0, 1_000);
    let w = (&mut b, &mut walks);
    let nearest = nearest_over(w, (&mut now, &mut next), 120, all);
    println!("#12300 four round a table up at once: nearest {nearest} µm");
    assert!((1..=4).all(|n| b.slots.held_by(id(n)).is_none()), "all up");
    assert!(nearest >= ROOM, "{nearest} µm");
}

/// #12300: once somebody sits, ten to forty people are sent from all sides to the seat's way out, or to points all round it,
/// and stand where their walks end. The sitter is up in 2 s, past nobody: it comes nearer to none of them than two bodies'
/// room, or than they already stood to it. Before, its way was chosen by where it ends, and it went past them at 131 to
/// 300 mm.
#[test]
fn i12300_who_gets_up_with_people_all_round_passes_nobody() {
    let feet = Vec3::new(0, 0, 8_450_000);
    let round = |k: u64, n: u64, r: i64| {
        let (s, c) = (k as f64 / n as f64 * std::f64::consts::TAU).sin_cos();
        let r = (r * 1000) as f64;
        Vec3::new((c * r) as i64, 0, feet.z + (s * r) as i64)
    };
    for (n, r) in [10, 16, 24, 40]
        .into_iter()
        .flat_map(|n| [(n, 0), (n, 400), (n, 500), (n, 700)])
    {
        let mut from = vec![feet];
        from.extend((0..n).map(|k| round(k, n, 4_000)));
        let (mut b, ground) = parted(&[], &from);
        b.add_place(bench(ground, 0, 8 * M)).unwrap();
        let mut all = vec![(0, id(12), asks(1, Ask::Sit { thing: id(50) }))];
        for k in 0..n {
            worldd::orders::end(&mut b, id(k + 2), "souls:order-cancelled", 0);
            let to = Ask::Walk {
                node: ground,
                point: Some(round(k, n, r)),
                gait: None,
            };
            all.push((40, id(100 + k), asks(k + 2, to)));
        }
        let mut walks = Walks::default();
        let (mut now, mut next) = (0, 1_000);
        let w = (&mut b, &mut walks);
        nearest_over(w, (&mut now, &mut next), 800, all);
        assert_eq!(b.slots.held_by(id(1)), Some(id(50)), "it sits");
        let seat = Vec3::new(0, 0, 8 * M);
        let stood = (0..n).map(|k| apart(at(&b, id(k + 2)).1, seat));
        let stood = stood.min().unwrap();
        let up = vec![(0, id(14), asks(1, Ask::Rise))];
        let w = (&mut b, &mut walks);
        let nearest = nearest_over(w, (&mut now, &mut next), 40, up);
        let case = format!("{n} sent to {r} mm all round");
        assert_eq!(b.slots.held_by(id(1)), None, "{case}: up in 2 s");
        let w = (&mut b, &mut walks);
        let nearest = nearest.min(nearest_over(w, (&mut now, &mut next), 100, vec![]));
        println!("#12300 {case}: nearest {nearest} µm, the sitter had {stood}");
        assert!(nearest >= ROOM.min(stood - 1_000), "{case}: {nearest} µm");
    }
}
