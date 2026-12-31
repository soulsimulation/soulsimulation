use super::*;
use replica::pose::{Frame, Pose, Quat, Support};

#[test]
fn a_holder_keeps_its_stance_when_the_bend_loses_contact() {
    let hands = grips::HOLD_HANDS.map(|y| Vec3::new(0, y, 0));
    let start = Vec3::new(280_000, 0, 615_000);
    let end = Vec3::new(570_000, 0, 0);
    let bend = Vec3::new(end.x, 0, start.z);
    assert!(stance_reaches(start, &[end], hands));
    assert!(!stance_reaches(start, &[bend, end], hands));
    assert!(stance_reaches(
        start,
        &[Vec3::new(300_000, 0, 610_000), end],
        hands
    ));
}

/// 0.135 E21 follow-up: a touch's reach to a seated Soul (an accept, a role's move) is from its seat. The testworld
/// building (60 m west, turned 33°) read as a bench whose end seat is 9.5 m from its origin: a Soul standing 0.4 m
/// from that seat is 0.4 m from the seated one, both ways, inside a handshake's reach; before, it was measured from
/// the bench's origin, 9.5 m off.
#[test]
fn a_touch_reaches_a_seated_body_at_its_seat() {
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let imported = import_eden::load(&generated.text).expect("the imported world");
    let (ground, bench) = (imported.nodes["ground"], imported.nodes["building"]);
    let tree = &imported.tree;
    let node = tree.node(tree.handle(bench).unwrap()).unwrap();
    let end_x = testworld::BUILDING_LENGTH / 2 + 1_500;
    let entry = replica::rules::json::parse(&format!(
        r#"{{"slots":{{"middle":{{"admits":"body","at_mm":[0,450,0]}},"end":{{"admits":"body","at_mm":[{end_x},450,0]}}}}}}"#
    ))
    .unwrap();
    let entries = Json::Obj(vec![(plain(node.kind().as_str()).to_owned(), entry)]);
    let place = node.place().unwrap();
    let out = |x: i64, z: i64| {
        let d = place
            .orientation
            .rotate(Vec3::new(x * 1000, 0, z * 1000))
            .unwrap();
        place.position.plus(d).unwrap()
    };
    let seated = Pose {
        frame: Frame {
            node: bench,
            slot: Some(2),
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let standing = Pose {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position: out(end_x, 400),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    };
    let id = |n: u64| Id::new(Scope([0xce; 16]), n).unwrap();
    let feet = Feet(BTreeMap::from([
        (id(1), feet_of(tree, &entries, &seated, 0)),
        (id(2), feet_of(tree, &entries, &standing, 0)),
    ]));
    let d = |a, b| {
        feet.distance(
            id(a),
            &Effector::Held,
            None,
            id(b),
            &Name::new("p").unwrap(),
        )
        .expect("one floor")
    };
    let (to, from) = (d(2, 1), d(1, 2));
    println!("a touch from 0.4 m off the end slot: {to} µm, {from} µm back");
    assert!((to - 400_000).abs() <= 10_000, "to the seated Soul: {to}");
    assert_eq!(to, from);
    // With no entry for the bench its seat is not found: the old measure, from the bench's origin, 9.5 m off.
    assert_eq!(feet_of(tree, &Json::Null, &seated, 0), (bench, [0, 0]));
}

/// #8972: a rider's feet are where its seat's run has it now, not where the seat started. The bench of
/// [`a_touch_reaches_a_seated_body_at_its_seat`], its end seat made to run as a lift's cabin does
/// (`replica::schedule::F_SEAT_COURSES`): standing 10 s at its own point, then 4 m along the bench's z at 1 m/s to a
/// far stop it stands at from 14 s to 24 s. A Soul on the ground 0.4 m past the far stop is 0.4 m from the rider
/// there, both ways, and 4.4 m from it while the seat stands at its start. Before, the rider was measured from where
/// its seat started at any time: 4.4 m at the far stop too.
#[test]
fn a_rider_and_a_body_on_the_ground_are_measured_from_where_the_seat_is_now() {
    use replica::effects::{Body, Change, ChangeRec, Envelope, Part, Rest};
    use replica::schedule::course::{Course, Shape, Station};
    const S: Micros = 1_000_000;
    let generated = testworld::generate(1, 0).expect("the synthetic world");
    let mut imported = import_eden::load(&generated.text).expect("the imported world");
    let (ground, bench) = (imported.nodes["ground"], imported.nodes["building"]);
    let end_x = testworld::BUILDING_LENGTH / 2 + 1_500;
    let station = |z: i64| Station {
        at: Vec3::new(end_x * 1000, 450_000, z),
        dwell: 10 * S,
    };
    let run = Course {
        stations: vec![station(0), station(4_000_000)],
        shape: Shape::ThereAndBack,
        speed: 1_000_000,
        t0: 0,
        within: 1_000 * S,
        going: Default::default(),
    };
    run.load().expect("the run loads");
    let header = Header::read(&imported.log.0).expect("the import's header");
    let tree = &mut imported.tree;
    let set = Effect {
        envelope: Envelope {
            sequence: tree.next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node: bench,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: bench,
                field: replica::schedule::F_SEAT_COURSES,
                to: replica::encode::Value::Map(BTreeMap::from([(2, run.to_value())])),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = replica::encode::Value::Map(BTreeMap::from([
        (1, replica::encode::Value::Bytes(header.hash().to_bytes())),
        (2, replica::encode::Value::Array(vec![set.to_value()])),
    ]));
    let part = Part::read(&replica::encode::encode(&part).unwrap()).unwrap();
    tree.apply(&header, &part).expect("the run is set");
    let tree = &*tree;
    let node = tree.node(tree.handle(bench).unwrap()).unwrap();
    let entry = replica::rules::json::parse(&format!(
        r#"{{"slots":{{"middle":{{"admits":"body","at_mm":[0,450,0]}},"end":{{"admits":"body","at_mm":[{end_x},450,0]}}}}}}"#
    ))
    .unwrap();
    let entries = Json::Obj(vec![(plain(node.kind().as_str()).to_owned(), entry)]);
    let place = node.place().unwrap();
    let out = |x: i64, z: i64| {
        let d = place
            .orientation
            .rotate(Vec3::new(x * 1000, 0, z * 1000))
            .unwrap();
        place.position.plus(d).unwrap()
    };
    let riding = Pose {
        frame: Frame {
            node: bench,
            slot: Some(2),
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let standing = Pose {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position: out(end_x, 4_400),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    };
    let id = |n: u64| Id::new(Scope([0xce; 16]), n).unwrap();
    let apart = |now: Micros| {
        let feet = Feet(BTreeMap::from([
            (id(1), feet_of(tree, &entries, &riding, now)),
            (id(2), feet_of(tree, &entries, &standing, now)),
        ]));
        let d = |a, b| {
            feet.distance(
                id(a),
                &Effector::Held,
                None,
                id(b),
                &Name::new("p").unwrap(),
            )
            .expect("one floor")
        };
        let (to, from) = (d(2, 1), d(1, 2));
        assert_eq!(to, from, "at {now} µs");
        to
    };
    let (at_start, at_far) = (apart(5 * S), apart(18 * S));
    println!(
        "from the ground to the rider: {at_start} µm at its start, {at_far} µm at its far stop"
    );
    assert!(
        (at_start - 4_400_000).abs() <= 10_000,
        "at its start: {at_start}"
    );
    assert!(
        (at_far - 400_000).abs() <= 10_000,
        "at its far stop: {at_far}"
    );
}
