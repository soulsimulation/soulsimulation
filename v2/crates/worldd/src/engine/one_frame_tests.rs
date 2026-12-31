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

/// #9122: a crew split by a doorway is read in one frame. Its front stands just inside a building (on the lowest
/// floor's node, in that floor's frame), its back outside on the open ground 2 m from it. Read in the carry's own
/// frame the two are 2 m apart and the carry is not stretched; as each is written (main) the front is read in the
/// floor's frame as if it were the ground's, somewhere else, and the carry breaks off `souls:carriers-apart`. A
/// bystander inside the door stands under a load that would land there, read where it is (main: no body on another
/// node was ever under a load); one a storey up over the same spot does not.
#[test]
fn a_crew_split_by_a_doorway_and_the_bodies_round_it_are_read_in_the_carrys_frame() {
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
    let k = Vec3::new(f.x + 2 * M, f.y, f.z);
    let mut mint = Minter::new(Scope([0x91; 16]));
    let mut id = || mint.mint().unwrap();
    let (front, back, by, above) = (id(), id(), id(), id());
    let leg = |n: &str| replica::bodies::Resource {
        name: Name::new(n).expect("a fixed name"),
        class: replica::bodies::Class::Locomotion,
        slot: None,
    };
    let family = || replica::bodies::Family {
        name: Name::new("souls:humanoid").expect("a fixed name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    };
    let near = Vec3::new(M + 300_000, 0, M);
    let mut c = Controller::new();
    for b in [
        body(front, floor, inside),
        body(back, ground, k),
        body(by, floor, near),
        // A floor's node is at its building's origin: a body upstairs has its storey's height in its own y.
        body(above, upper, Vec3::new(near.x, 3 * M, near.z)),
    ] {
        c.add(family(), b).expect("added");
    }
    // The joint's reading: both ends in the carry's frame (the open ground's, where it was lifted).
    let (fo, ko) = (
        stands_on(tree, &c, ground, front).unwrap(),
        stands_on(tree, &c, ground, back).unwrap(),
    );
    // Carried through the tree's root, so within a few µm of the direct move.
    let close = |a: Vec3, b: Vec3| {
        (a.x - b.x).abs() <= 10 && (a.y - b.y).abs() <= 10 && (a.z - b.z).abs() <= 10
    };
    assert!(close(fo, f) && ko == k, "{fo:?} {f:?} {ko:?} {k:?}");
    let raw = stands(&c, front).unwrap();
    assert_eq!(raw, (floor, inside), "as it is written: the floor's frame");
    assert_ne!(inside, f, "the floor's frame is not the open ground's");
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
    carry.span = 2 * M;
    assert!(!carry.stretched(fo, ko), "2 m apart, as at the lift");
    assert!(
        carry.stretched(raw.1, ko),
        "main: read as written, torn apart"
    );
    // The bodies round it: where a load would land just inside the door.
    let q = |dx: i64, dz: i64| [f.x + dx, f.z + dz];
    let outline = [q(-M, -M), q(M, -M), q(M, M), q(-M, M)];
    let crew = [front, back];
    let given = |thing: Id, slot: u64| (thing == floor && slot == 9).then_some(near);
    let points =
        |_: &Tree, thing, slot| given(thing, slot).map(|at| sim::setdown::Given { at, stand: at });
    let places = carry_room::PlacesNow {
        points: &points,
        now: 0,
    };
    let under_at = |level: i64| under(&c, tree, (ground, level), &outline, &crew, places);
    assert_eq!(
        under_at(f.y),
        BTreeSet::from([by]),
        "the one inside the door, not the one upstairs"
    );
    assert!(
        !under_at(f.y + 3 * M).contains(&by),
        "a load a storey up is not over it"
    );
    // #9224: one seated in a place its thing lists no point for is under it where the thing's entry puts it, and in
    // nobody's way where nothing says where the place is.
    // The same for a carrier's way in a turn, here from its place to theirs (`by` stands there too, as a carrier).
    let ways = [(front, vec![f, x.point(near).unwrap()]), (by, Vec::new())];
    for (who, slot) in [(id(), 10), (id(), 9)] {
        let mut b = body(who, floor, Vec3::ZERO);
        b.pose.frame.slot = Some(slot);
        b.pose.support = Support::Slot;
        c.add(family(), b).expect("added");
        let found = under(&c, tree, (ground, f.y), &outline, &crew, places);
        assert_eq!(found.contains(&who), slot == 9, "place {slot}");
        let turn = turning::check_turn_room(tree, &c, ground, &ways, places);
        let named = turn.is_err_and(|r| r.detail.contains(&show(who)));
        assert_eq!(named, slot == 9, "place {slot}: in a turn's way");
    }
    let on = Onto::of(ground);
    assert_eq!(beside_in(tree, &c, (&on, f.y), above), None);
    let at = beside_in(tree, &c, (&on, f.y), by).expect("beside the carry");
    let there = x.point(near).unwrap();
    assert!(
        (at[0] - there.x).abs() <= 10 && (at[1] - there.z).abs() <= 10,
        "placed where it is: {at:?} {there:?}"
    );
}
