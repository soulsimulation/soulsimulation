//! #11952: whoever fits through an ordinary doorway walks through it. The test house has a doorway and a corridor of 900 mm
//! on its upper floor and a stair of 1,000 mm; a medium body is 780 mm across. It walks down to the ground floor, up again,
//! and through the doorway aslant both ways, and keeps clear of walls and frames all the way. Before, it was refused
//! `link-end-off-ground`: the ground was cut 451 mm to each side of its middle, two millimetres more than there are.
mod common;

use common::{humanoid, id, route, town_of};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::ground::clearance;
use sim::ground::scene::solids_under;
use sim::host::Runner;
use sim::links::swept::met;
use sim::unstick::Ladder;
use sim::walk::World;
use testworld::{CORRIDOR_WIDTH, DOOR_NARROW, STOREY};

const SPEED: i64 = 1_400_000;
const TICK: i64 = 50_000;

#[test]
fn i11952_a_medium_body_goes_through_a_doorway_of_900_mm() {
    assert_eq!((DOOR_NARROW, CORRIDOR_WIDTH), (900, 900));
    let w = testworld::generate(1, 0).expect("the test world");
    let up = |x: i64, z: i64| ("building/floor-1", Vec3::new(x, STOREY * 1_000, z));
    let down = ("building/floor-0", Vec3::new(-4_500_000, 0, 4_000_000));
    let far = up(4_500_000, 4_700_000);
    for size in [Size::Standard, Size::Medium] {
        for (what, from, to) in [
            ("down", far, down),
            ("up", down, far),
            ("aslant", far, up(-2_700_000, 2_000_000)),
            ("aslant back", up(-2_700_000, -2_000_000), far),
        ] {
            let what = format!("{} {what}", size.name());
            let (mut t, nodes) = town_of(
                import_eden::load(&w.text).expect("loads"),
                b"souls/narrow/1",
            );
            t.prepare_classes([size]).expect("the size's ground");
            let build = Build {
                size,
                ..Build::STANDARD
            };
            let me = id(1);
            t.set_class(me, size);
            let body = t.surfaces_for(size).unwrap()[&nodes[from.0]]
                .place_built(
                    me,
                    Frame {
                        node: nodes[from.0],
                        slot: None,
                    },
                    from.1,
                    Quat::IDENTITY,
                    build,
                )
                .unwrap_or_else(|e| panic!("{what}: it stands at its start: {}", e.detail));
            let legs = t
                .plan(&body, nodes[to.0], to.1)
                .unwrap_or_else(|e| panic!("{what}: it has a way: {}: {}", e.name, e.detail));
            let mut c = Runner::new(TICK);
            c.controller
                .add_built(humanoid(), body, build)
                .expect("added");
            c.start(me, route(&legs, SPEED, TICK)).expect("walks");
            let mut ladder = Ladder::new();
            ladder.add(me, me, SPEED, nodes[to.0], to.1, legs);
            let floor = nodes["building/floor-1"];
            let (mut line, mut ticks) = (Vec::new(), 0);
            while !ladder.done(&c) {
                ticks += 1;
                assert!(ticks < 1_000, "{what}: it comes to an end");
                ladder
                    .step(&mut c, &mut t)
                    .unwrap_or_else(|e| panic!("{what}: tick {ticks}: {}: {}", e.name, e.detail));
                let p = c.controller.body(me).expect("it").pose;
                if p.frame.node == floor && p.position.y == STOREY * 1_000 {
                    line.push(p.position);
                }
            }
            let end = c.controller.body(me).expect("it").pose;
            let off = (end.position.x - to.1.x).abs() + (end.position.z - to.1.z).abs();
            assert!(
                end.frame.node == nodes[to.0] && off < 200_000,
                "{what}: it is where it was sent: {end:?}"
            );
            let h = t.tree.handle(floor).unwrap();
            let n = t.tree.node(h).unwrap();
            assert_eq!(
                n.place().map_or(Vec3::ZERO, |p| p.position),
                Vec3::ZERO,
                "its floor is measured as the house is"
            );
            let house = t.tree.handle(n.parent().unwrap()).unwrap();
            let solids = solids_under(&t.tree, house, house).expect("the house's solids");
            let keeps = (size.radius_mm() + clearance(size.radius_mm()) - 5) * 1_000;
            let near = met(&line, &solids, keeps);
            assert!(
                near.is_empty(),
                "{what}: it keeps clear of {:?}",
                near.first()
                    .map(|m| (line[m.stretch], solids[m.solid].ring))
            );
            println!(
                "i11952 | {what} | done in {ticks} ticks, clear of everything by {} mm",
                keeps / 1_000 - size.radius_mm()
            );
        }
    }
}
