//! #11654: half a hull in a house stands there when its creator says that it is meant so, as a thing of the house, and
//! nothing else an edit is refused for is any other for it. In the test world's building, whose outer wall runs at 8 m.

use super::walls::{House, house};
use super::*;
use crate::edit::safety::{Apart, To, Who};
use crate::ground::scene::{F_SURFACES, FLOOR};
use crate::structure::Structure;
use replica::edit::{BURIES, CUTS_OFF, Through};
use replica::intents::NextStep;

/// A hull's two sides, 6 m long, and what closes it at its ends, 2.4 m wide.
const SIDES: [&[i64]; 2] = [
    &[0, -1_200, 3_000, 60, 0, 0, 2_200],
    &[0, 1_200, 3_000, 60, 0, 0, 2_200],
];
const END: [&[i64]; 1] = [&[0, 0, 60, 1_200, 0, 0, 2_200]];
/// Where its middle is, in the building's frame, mm: in the outer wall.
const MIDDLE: [i64; 3] = [8_000, 0, 2_500];

impl House {
    /// The building's place on the open ground.
    fn building(&self) -> replica::tree::Place {
        let tree = self.copy.tree();
        let n = tree.handle(self.id("building")).and_then(|h| tree.node(h));
        n.unwrap().place().unwrap()
    }

    /// A thing on the open ground, as op `n` places it, at `at` and turned as the building is, in the building's frame.
    fn outside(&self, n: u64, at: [i64; 3], f: BTreeMap<u64, Value>) -> Op {
        let b = self.building();
        let at = at.map(|v| v * 1000);
        let at = b
            .orientation
            .rotate(Vec3::new(at[0], at[1], at[2]))
            .unwrap();
        let mut op = place(n, &self.kind, Ref::Node(self.ground), None, [0, 0, 0], f);
        let Op::Place { at: spot, .. } = &mut op else {
            unreachable!("a place")
        };
        spot.position = b.position.plus(at).unwrap();
        spot.orientation = b.orientation;
        op
    }

    /// `first`, the place of a hull's sides, with its two ends in it.
    fn hull(&self, first: Op) -> Vec<Op> {
        let end = |n, x| {
            let f = fields(&END, &[]);
            place(n, &self.kind, Ref::New(1), None, [x, 0, 0], f)
        };
        vec![first, end(2, -2_940), end(3, 2_940)]
    }

    fn hull_outside(&self) -> Vec<Op> {
        self.hull(self.outside(1, MIDDLE, fields(&SIDES, &[])))
    }

    fn hull_inside(&self, middle: [i64; 3]) -> Vec<Op> {
        let building = Ref::Node(self.id("building"));
        let sides = fields(&SIDES, &[]);
        self.hull(place(1, &self.kind, building, None, middle, sides))
    }

    /// The edit of `ops` by the world's own creator, who says of `through` that they are meant so.
    fn planned(&self, ops: Vec<Op>, through: &[u64]) -> crate::edit::Planned {
        let through = Through {
            ops: through.iter().copied().collect(),
            sent: ops.len() as u64,
        };
        let checked = Checked {
            through: Some(through),
            ..checked(ops)
        };
        plan(checked, &self.copy, Some(self.ground)).expect("a plan")
    }

    fn said(
        &mut self,
        ops: Vec<Op>,
        through: &[u64],
        bodies: &[Who],
    ) -> Result<BTreeMap<u64, Id>, Refused> {
        let p = self.planned(ops, through);
        let scope = 0x30 + self.copy.version() as u8;
        let mut minter = Minter::new(Scope([scope; 16]));
        commit(&mut self.copy, &mut minter, &p, bodies, 0).map(|c| c.names)
    }

    /// How much of `on` is walked, m².
    fn walked(&self, on: Id) -> i64 {
        let map = crate::routes::Map::build(self.copy.tree(), self.ground, &|_| 0).unwrap();
        let pieces = 0..map.parts(crate::routes::ALL).len() as u32;
        let mut twice = 0;
        for q in pieces.filter(|q| map.patch_of(*q).node == on) {
            let p = map.piece(q);
            twice += (p.triangles.iter())
                .map(|t| {
                    let [a, b, c] = t.map(|k| p.vertices[k as usize].map(i64::from));
                    let [u, v] = [b, c].map(|p| [p[0] - a[0], p[2] - a[2]]);
                    (u[0] * v[1] - u[1] * v[0]).abs()
                })
                .sum::<i64>();
        }
        twice / 2_000_000
    }

    /// A Soul that stands on the ground floor.
    fn standing(&self, at: [i64; 3]) -> Who {
        let floor = self.id("building/floor-0");
        Who {
            soul: Id::new(Scope([0xb0; 16]), 1).unwrap(),
            body: Id::new(Scope([0xb0; 16]), 2).unwrap(),
            pose: Pose {
                frame: Frame {
                    node: floor,
                    slot: None,
                },
                position: Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: floor,
                    height: 0,
                },
            },
            has: crate::routes::ALL,
            crossing: None,
            rise: None,
            held_at: None,
        }
    }
}

fn no_joints() -> Structure {
    Structure::default()
}

/// Which operation the way to mean it is said of.
fn meant(next: &Option<NextStep>) -> Option<u64> {
    match next {
        Some(NextStep::Put { meant, .. }) => *meant,
        Some(NextStep::Meant { op }) => Some(*op),
        _ => None,
    }
}

const OFFER: &str = "; if meant so, say \"through\"";

/// Without the word it is refused, with the word's name and the operation that puts the whole of it; with the word on the
/// open ground it is refused with its place in the house; sent so it stands, and people inside and outside walk round it.
#[test]
fn i11654_half_a_hull_in_a_house_stands_as_a_thing_of_it_when_it_is_meant() {
    let mut h = house();
    let (building, floor) = (h.id("building"), h.id("building/floor-0"));
    // Without the word one whose middle is in a wall of its holder is put on that wall's top (#7503).
    for ops in [h.hull_outside(), h.hull_inside([7_500, 0, 2_500])] {
        let next = h.planned(ops.clone(), &[]).instead(&no_joints());
        assert_eq!(meant(&next), Some(0));
        let r = h.said(ops.clone(), &[], &[]).expect_err("without the word");
        assert_eq!((r.name, r.op), (OVERLAPS, Some(0)), "{}", r.detail);
        assert!(r.detail.ends_with(OFFER), "{}", r.detail);
        assert!(
            r.detail.len() <= replica::intents::DETAIL_MOST,
            "{}",
            r.detail
        );
        // Said of a part of it, it goes for that part alone.
        let r = h.said(ops, &[1], &[]).expect_err("of an end alone");
        assert_eq!(r.name, OVERLAPS, "{}", r.detail);
    }

    let mut ops = h.hull_outside();
    let next = h.planned(ops.clone(), &[0]).instead(&no_joints());
    let r = h
        .said(ops.clone(), &[0], &[])
        .expect_err("on the open ground");
    let words = format!(
        "the edit's place 1 would stand on a floor of {0}, whose floors only its own things stand on; next: put it in \
         {0}, at (8.00, ",
        show(building)
    );
    assert_eq!(r.name, OVERLAPS, "{}", r.detail);
    assert!(r.detail.starts_with(&words), "{}", r.detail);
    let Some(NextStep::Put {
        op: 0,
        parent,
        at,
        turn: Some(turn),
        meant: None,
    }) = next
    else {
        panic!("its place in the house: {next:?}")
    };
    assert_eq!(parent, Some(building));
    let off = |a: i64, b: i64| (a - b).abs();
    let there = (0..3).all(|k| off(at[k], MIDDLE[k] * 1000) <= 10);
    assert!(there, "{at:?}");
    let unturned = Quat::IDENTITY.parts();
    let straight = (0..4).all(|k| off(turn.parts()[k], unturned[k]) <= 10);
    assert!(straight, "{turn:?}");

    let Op::Place {
        parent, at: spot, ..
    } = &mut ops[0]
    else {
        unreachable!("a place")
    };
    *parent = Ref::Node(building);
    (spot.position, spot.orientation) = (Vec3::new(at[0], at[1], at[2]), turn);
    let nodes = [floor, h.ground];
    let before = nodes.map(|on| h.walked(on));
    let made = h
        .said(ops, &[0], &[])
        .unwrap_or_else(|r| panic!("meant so: {}", r.detail));
    let after = nodes.map(|on| h.walked(on));
    assert!(
        (0..2).all(|k| after[k] < before[k]),
        "{before:?}, {after:?}"
    );

    // It stood through that wall, so it may be moved along it with no word; not into another thing.
    let to = |x: i64, z: i64| {
        let mut op = moved(made[&1], [x, 0, z]);
        if let Op::Move { at, .. } = &mut op {
            at.support = Support::None;
        }
        op
    };
    h.said(vec![to(8_000, 1_500)], &[], &[])
        .unwrap_or_else(|r| panic!("along the wall: {}", r.detail));
    let post = fields(&[&[0, 0, 60, 60, 0, 0, 1_000]], &[]);
    let post = h.outside(1, [10_000, 0, 3_700], post);
    h.said(vec![post], &[], &[]).expect("beside it");
    let r = h
        .said(vec![to(8_000, 2_500)], &[], &[])
        .expect_err("into the post");
    assert!(r.detail.ends_with(OFFER), "{}", r.detail);
    h.said(vec![to(8_000, 2_500)], &[0], &[]).expect("meant so");
}

/// What is through a wall over everyone's head is on no floor: it stays a thing of the open ground.
#[test]
fn i11654_a_beam_over_everyones_head_goes_through_a_wall_as_it_is() {
    let mut h = house();
    let beam = fields(&[&[0, 0, 3_000, 60, 0, 2_400, 2_600]], &[]);
    let beam = h.outside(1, MIDDLE, beam);
    let r = h.said(vec![beam.clone()], &[], &[]).expect_err("no word");
    assert!(r.detail.ends_with(OFFER), "{}", r.detail);
    let floor = h.id("building/floor-0");
    let before = h.walked(floor);
    h.said(vec![beam], &[0], &[])
        .unwrap_or_else(|r| panic!("meant so: {}", r.detail));
    assert_eq!(h.walked(floor), before);
}

/// Nobody is buried under it or shut in with it, meant or not.
#[test]
fn i11654_what_is_meant_buries_nobody_and_shuts_nobody_in() {
    for (at, name) in [([6_500, 0, 3_700], BURIES), ([6_500, 0, 2_500], CUTS_OFF)] {
        let mut h = house();
        let who = h.standing(at);
        let r = h.said(h.hull_inside(MIDDLE), &[0], &[who]).expect_err(name);
        assert_eq!(r.name, name, "{}", r.detail);
    }
    let mut h = house();
    let who = h.standing([-5_000, 0, 2_500]);
    h.said(h.hull_inside(MIDDLE), &[0], &[who])
        .expect("elsewhere in the house");
}

/// On the floors of two at once it is in neither: a hull through the house and a deck beside it.
#[test]
fn i11654_what_is_on_the_floors_of_two_is_refused() {
    let mut h = house();
    let floor = |k: &&Name| plain(k.as_str()) == FLOOR;
    let floor = h.copy.header().kinds.iter().find(floor).cloned().unwrap();
    let ring = rows(&[
        &[-1_500, -1_500],
        &[1_500, -1_500],
        &[1_500, 1_500],
        &[-1_500, 1_500],
    ]);
    let surface = Value::Array(vec![Value::Array(vec![Value::Uint(0), ring])]);
    let post = fields(&[&[0, 0, 60, 1_500, 0, 0, 1_000]], &[]);
    let deck = vec![
        h.outside(1, [10_500, 0, 2_500], post),
        place(
            2,
            &floor,
            Ref::New(1),
            None,
            [0, 0, 0],
            BTreeMap::from([(F_SURFACES, surface)]),
        ),
    ];
    let deck = h
        .said(deck, &[], &[])
        .unwrap_or_else(|r| panic!("a deck: {}", r.detail))[&1];
    let building = h.id("building");
    for ops in [h.hull_outside(), h.hull_inside(MIDDLE)] {
        let p = h.planned(ops.clone(), &[0]);
        let both = |o: &Overlap| match o.apart {
            Some(Apart {
                building: on,
                to: To::Two(other),
                ..
            }) => [on, other] == [building, deck] || [on, other] == [deck, building],
            _ => false,
        };
        assert!(p.overlaps.iter().any(both), "{:?}", p.overlaps);
        assert_eq!(p.instead(&no_joints()), None);
        let r = h.said(ops, &[0], &[]).expect_err("in two");
        assert!(
            r.detail.contains("can be in one building only"),
            "{}",
            r.detail
        );
    }
}

/// A part of an assembly is stood through by nothing, meant or not, and nobody is told that it could be.
#[test]
fn i11654_nothing_goes_through_a_part_of_an_assembly() {
    let (copy, ground, _, crate_, kind) = world();
    let name = plain(kind.as_str());
    // A sheet rests on joists, and so does this kind here.
    let sheet = include_str!("../../../../structure/fixtures/test_sheet.json");
    let sheet = sheet.replace("mars:test_sheet", name);
    let joist = include_str!("../../../../structure/fixtures/test_joist.json");
    let parts = [(name.into(), sheet), ("joist".into(), joist.into())];
    let parts = Structure::from_entries(&crate::structure::entries_of(&parts));
    assert!(parts.is_part(name), "a part's kind");
    let small = fields(&[&[0, 0, 100, 100, 0, 0, 300]], &[]);
    let at = [-28_000, 100, -30_000];
    let op = place(1, &kind, Ref::Node(ground), None, at, small);
    for said in [BTreeSet::new(), BTreeSet::from([0])] {
        let through = Some(Through {
            ops: said.clone(),
            sent: 1,
        });
        let checked = Checked {
            through,
            ..checked(vec![op.clone()])
        };
        let p = plan(checked, &copy, Some(ground)).expect("a plan");
        let o = &p.overlaps[0];
        assert!([o.thing, o.other].contains(&crate_), "{o:?}");
        assert_eq!(meant(&p.instead(&parts)), None, "a part");
        assert!(p.instead(&parts).is_some(), "the free spot, as before");
        let of_things = p.instead(&no_joints());
        assert_eq!(of_things.is_some(), said.is_empty(), "{of_things:?}");
    }
}
