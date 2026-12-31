use super::*;
use crate::ground::Patch;
use crate::ground::scene::Xform;
use crate::links::{End, Link};
use replica::ids::Scope;

fn id(n: u64) -> Id {
    Id::new(Scope([94; 16]), n).unwrap()
}

fn v(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn link(n: u64, kind: Kind, nodes: [Id; 2], width: i64, ends: [End; 2], line: Vec<Vec3>) -> Link {
    Link {
        id: id(n),
        kind,
        nodes,
        owner: nodes[0],
        width,
        ends: [Some(ends[0]), Some(ends[1])],
        line,
        door: None,
        blocked: None,
        holds: Vec::new(),
        kept: None,
    }
}

fn building(floors: &[(Id, i64)], links: Vec<Link>) -> Building {
    let patch = || Patch {
        radius: HUMAN_RADIUS,
        pieces: Vec::new(),
        meets: Vec::new(),
    };
    Building {
        thing: id(1),
        links,
        floors: floors.iter().map(|&(f, y)| (f, (y, patch()))).collect(),
        place: Xform::IDENTITY,
        loose: Vec::new(),
        feet: Vec::new(),
        room: None,
        asked: Arc::default(),
    }
}

fn end(floor: Id, x0: i64, x1: i64, y: i64, z: i64) -> End {
    End {
        floor,
        a: v(x0, y, z),
        b: v(x1, y, z),
    }
}

/// #4072 (the cottage e_989779ca's landing lamp): a flight 1 m wide rising 2.8 m along +z from a floor to a
/// landing whose floor also reaches back over its foot. On the landing, 0.34 m in plan from the line where the
/// flight is 0.1 to 0.6 m up, is no stair (it was: 0.34 m against 0.85 m); the flight's top on the landing, its
/// foot on the floor below and the floor under it within a body's height still are.
#[test]
fn a_landing_over_a_stairs_foot_is_no_stair() {
    let (ground, f0, f1) = (id(2), id(3), id(4));
    let stair = link(
        5,
        Kind::Stairs,
        [f0, f1],
        1_000_000,
        [
            end(f0, -200_000, 200_000, 0, 0),
            end(f1, -200_000, 200_000, 2_800_000, 4_000_000),
        ],
        vec![v(0, 0, 0), v(0, 2_800_000, 4_000_000)],
    );
    let b = [building(&[(f0, 0), (f1, 2_800)], vec![stair])];
    let at = |node, p| in_passage(&b, &[], ground, node, p);
    assert!(
        !at(f1, v(340_000, 2_800_000, 500_000)),
        "the landing over the foot"
    );
    assert!(
        at(f1, v(340_000, 2_800_000, 3_900_000)),
        "the flight's top on the landing"
    );
    assert!(
        at(f1, v(0, 2_800_000, 4_500_000)),
        "within CLEAR of its top end"
    );
    assert!(
        at(f0, v(340_000, 0, 500_000)),
        "the flight's foot on the floor"
    );
    assert!(at(f0, v(0, 0, -600_000)), "within CLEAR of its foot end");
    // Under the flight: where it is 1.4 m up, a body standing there meets a body on it, so it is still a stair;
    // where it is 2.5 m up, over a standing body's height and more than half its width and half CLEAR in plan from
    // where it is 1.8 m up, it is not (whether a body may stand there is the floor's patch's to say, cut round the
    // flight's solids).
    assert!(
        at(f0, v(0, 0, 2_000_000)),
        "the floor under the flight's middle"
    );
    assert!(
        !at(f0, v(0, 0, 3_600_000)),
        "the floor under the flight's top"
    );
}

/// #4072 (the old-town arcade shops' bookshelves): a porch front 9 m wide steps down from the floor to the ground
/// along z = 0, the shop's floor behind it at z < 0. A place 3 m inside the shop is no doorway (it was: within
/// 4.85 m of the step's short line); the step's own band on the floor and on the ground still is, and a doorway's
/// band keeps its width.
#[test]
fn a_wide_steps_doorway_is_its_own_edge() {
    let (ground, f0, f1) = (id(2), id(3), id(4));
    let step = link(
        5,
        Kind::Step,
        [f0, ground],
        9_000_000,
        [
            end(f0, -4_300_000, 4_300_000, 0, -300_000),
            end(ground, -4_300_000, 4_300_000, 0, 400_000),
        ],
        vec![v(0, 0, -300_000), v(0, 0, 400_000)],
    );
    let door = link(
        6,
        Kind::Doorway,
        [f0, f1],
        1_000_000,
        [
            end(f0, -200_000, 200_000, 0, -10_300_000),
            end(f1, -200_000, 200_000, 0, -9_700_000),
        ],
        vec![v(0, 0, -10_300_000), v(0, 0, -9_700_000)],
    );
    let b = [building(&[(f0, 0), (f1, 0)], vec![step, door])];
    let at = |node, p| in_passage(&b, &[], ground, node, p);
    assert!(
        !at(f0, v(-2_000_000, 0, -3_000_000)),
        "the shop behind the porch"
    );
    assert!(
        !at(f0, v(0, 0, -1_200_000)),
        "behind the step's line, past its band"
    );
    assert!(
        at(f0, v(-2_000_000, 0, -800_000)),
        "the step's band on the floor"
    );
    assert!(
        at(f0, v(4_400_000, 0, -300_000)),
        "the step's band at its end"
    );
    assert!(
        at(ground, v(3_000_000, 0, 900_000)),
        "the step's band on the ground"
    );
    // A doorway's band: 0.8 m across its line keeps half its width and half CLEAR (0.85 m); 0.9 m is past it.
    assert!(
        at(f0, v(800_000, 0, -10_000_000)),
        "beside the doorway's line"
    );
    assert!(
        !at(f0, v(900_000, 0, -10_000_000)),
        "past the doorway's band"
    );
}
