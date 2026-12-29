//! #11952: whoever fits through an ordinary doorway walks through it. The test house has a doorway and a corridor of 900 mm
//! on its upper floor and a stair of 1,000 mm; a medium body is 780 mm across. It walks down to the ground floor, up again,
//! and through the doorway aslant both ways, and touches no wall and no frame on the way. Before, it was refused
//! `link-end-off-ground`: the ground was cut 451 mm to each side of its middle, two millimetres more than there are.
mod common;

use common::{id, town_of, walked};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::ground::scene::{solids_under, xform_to};
use sim::ground::with_clearance;
use sim::links::swept::met;
use testworld::{CORRIDOR_WIDTH, DOOR_NARROW, STOREY};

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
            let (ticks, line) = walked(&mut t, body, size, nodes[to.0], to.1)
                .unwrap_or_else(|why| panic!("{what}: {why}"));
            let floor = nodes["building/floor-1"];
            let h = t.tree.handle(floor).unwrap();
            let n = t.tree.node(h).unwrap();
            let house = t.tree.handle(n.parent().unwrap()).unwrap();
            // Every place it was at, as the house has it, whatever it stood on then: also in the doorway itself.
            let line: Vec<Vec3> = (line.into_iter())
                .filter_map(|(f, p)| {
                    let on = xform_to(&t.tree, t.tree.handle(f)?, house).ok()?;
                    on.point(p).ok()
                })
                .collect();
            let solids = solids_under(&t.tree, house, house).expect("the house's solids");
            // From one place to the next on the upper floor: how near it came to what stands in the house, less the
            // ground's rounding.
            let radius = size.radius_mm();
            let keeps = (with_clearance(radius) - 5).max(radius);
            let upstairs = |w: &&[Vec3]| w.iter().all(|p| p.y == STOREY * 1_000);
            let least = (line.windows(2).filter(upstairs))
                .map(|w| {
                    let gap = (0..=keeps)
                        .rev()
                        .find(|k| met(w, &solids, k * 1_000).is_empty());
                    (gap.unwrap_or(-1), w[0], w[1])
                })
                .min_by_key(|(gap, ..)| *gap)
                .expect("it walks on the upper floor");
            println!(
                "i11952 | {what} | done in {ticks} ticks, {} mm clear at the least: {least:?}",
                least.0 - radius
            );
            assert_eq!(
                least.0, keeps,
                "{what}: nearer to a wall than it keeps: {least:?}"
            );
        }
    }
}
