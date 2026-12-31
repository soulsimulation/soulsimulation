use super::*;
use replica::pose::{Frame, Pose, Quat, Support};

fn body(id: Id, node: Id, at: Vec3) -> sim::mover::Body {
    sim::mover::Body {
        height_mm: 1_700,
        id,
        pose: Pose {
            frame: Frame { node, slot: None },
            position: at,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: node,
                height: 0,
            },
        },
        linear: Vec3::ZERO,
        piece: 0,
        tri: 0,
    }
}

/// #9123: when a carry is handed over, and which step onto another floor a member may take. A carry lifted on the
/// open ground is handed to a building's lowest floor at the tick both its carriers stand there: not while one is
/// still outside, not with a step of it unwritten, and not again once it works there. A member's step from the
/// open ground onto that floor at its own level may be taken; one that would stand it a storey up may not. Main
/// has neither: a carry keeps the frame of its lift for good.
#[test]
fn a_carry_is_handed_over_when_every_carrier_stands_on_the_new_floor() {
    const M: i64 = 1_000_000;
    let w = testworld::generate(1, 40).expect("a world");
    let im = import_eden::load(&w.text).expect("the world loads");
    let tree = &im.tree;
    let (ground, floor, upper) = (
        im.nodes["ground"],
        im.nodes["building/floor-0"],
        im.nodes["building/floor-1"],
    );
    let x = sim::ground::scene::xform_to(
        tree,
        tree.handle(floor).unwrap(),
        tree.handle(ground).unwrap(),
    )
    .unwrap();
    let inside = Vec3::new(M, 0, M);
    let f = x.point(inside).unwrap();
    let outside = Vec3::new(f.x + 2 * M, f.y, f.z);
    let mut mint = Minter::new(Scope([0x92; 16]));
    let mut id = || mint.mint().unwrap();
    let (front, back) = (id(), id());
    let leg = |n: &str| replica::bodies::Resource {
        name: Name::new(n).expect("a fixed name"),
        class: replica::bodies::Class::Locomotion,
        slot: None,
    };
    let family = || replica::bodies::Family {
        name: Name::new("souls:humanoid").expect("a fixed name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    };
    let world = |back_at: (Id, Vec3)| {
        let mut c = Controller::new();
        c.add(family(), body(front, floor, inside)).expect("added");
        c.add(family(), body(back, back_at.0, back_at.1))
            .expect("added");
        c
    };
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let rules = Rules {
        sizes: Default::default(),
        kinds: BTreeMap::new(),
        souls: BTreeSet::new(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
        lends: Default::default(),
    };
    let everyone = replica::world_model::Audience::Everyone;
    let header = Header::read(&fixture).unwrap();
    let mut carry = Carry::new(id(), id(), ground, everyone, header, rules);
    let crew = [front, back];
    let split = world((ground, outside));
    assert_eq!(handed_to(tree, &split, &carry, &crew), None, "one outside");
    let both = world((floor, Vec3::new(3 * M, 0, M)));
    assert_eq!(handed_to(tree, &both, &carry, &crew), Some(floor));
    carry.staged = Some(sim::activity::carry::Staged {
        node: (f, Quat::IDENTITY),
        sample: (f, Quat::IDENTITY),
        lift: None,
    });
    assert_eq!(
        handed_to(tree, &both, &carry, &crew),
        None,
        "a step unwritten"
    );
    // The tick writes the step its crew took, then hands the carry over: with the step written (here to a tree
    // that has no node for it; the step is taken off the carry either way) it is handed over in that tick.
    let mut written = tree.frozen();
    let _ = carry.write_staged(&mut written, 1_000);
    assert_eq!(
        handed_to(tree, &both, &carry, &crew),
        Some(floor),
        "the step written"
    );
    carry.move_onto(tree, floor).expect("handed over");
    assert_eq!(carry.ground, floor);
    assert_eq!(
        handed_to(tree, &both, &carry, &crew),
        None,
        "it works there"
    );

    // A member's step onto another floor, read in the frame of a carry on the open ground.
    let carry = {
        let header = Header::read(&fixture).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let everyone = replica::world_model::Audience::Everyone;
        Carry::new(carry.activity, carry.board, ground, everyone, header, rules)
    };
    let was = body(front, ground, Vec3::new(f.x + 300_000, f.y, f.z));
    let level = Some([was, body(front, floor, inside)]);
    assert!(may_cross(tree, &carry, carry.activity, level, floor));
    // A floor's node is at its building's origin: a body upstairs has its storey's height in its own y.
    let up = Some([
        was,
        body(front, upper, Vec3::new(inside.x, 3 * M, inside.z)),
    ]);
    assert!(!may_cross(tree, &carry, carry.activity, up, upper));
    assert!(!may_cross(tree, &carry, carry.activity, None, floor));
}
