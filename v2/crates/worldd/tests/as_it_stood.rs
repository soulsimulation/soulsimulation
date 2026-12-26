//! A village of another world comes in as it stood (#11065): things of one file may stand through each other and a hill
//! may run over the land's edge, for the world's own creator only; everything else an edit is held to stays, and a thing
//! that is not of the file is in the way as before.

use std::collections::BTreeMap;

use replica::apply::Replica;
use replica::edit::{Checked, Edit, Op, Ref, Refused, Spot, Stood, World, check};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter, Scope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json;
use replica::world_model::{Audience, plain};
use sim::edit::safety::{OVERLAPS, Who};

const M: i64 = 1_000_000;

fn id(scope: u8, n: u64) -> Id {
    Id::new(Scope([scope; 16]), n).expect("an id")
}

/// The template with nothing in it, 256 m of level land about its middle.
struct Village {
    live: Replica,
    world: World,
    ground: Id,
    minter: Minter,
}

impl Village {
    fn new() -> Village {
        let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
        let read = |f: &str| std::fs::read_to_string(format!("{root}/{f}")).expect(f);
        let kind = "eden:beach_sign".to_owned();
        let entry = json::parse(&read("content/kinds/scenery/beach_sign.json")).expect("its entry");
        let texts = [(kind.clone(), entry.to_json())];
        let facts = read("worlds/templates/empty/facts.json");
        let facts = worldd::courses::facts(&facts, &[(kind, entry)], |_| {}).expect("its facts");
        let im = import_eden::load_with(&facts, &texts).expect("it loads");
        let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
        let next = im.tree.to_state().next;
        Village {
            ground: im.nodes["ground"],
            live: Replica::restored(header, im.tree, next),
            world: World {
                creator: id(0xc0, 1),
                kinds: im.rules.kinds,
            },
            minter: Minter::new(Scope([0x5a; 16])),
        }
    }

    /// A box `half` mm to each side of its middle and 2 m high, at `at` m.
    fn block(&self, name: u64, at: [i64; 2], half: i64) -> Op {
        let kind = (self.world.kinds.keys())
            .find(|k| plain(k) == "eden:beach_sign")
            .expect("its kind");
        let int = |n: i64| Value::Uint(n.unsigned_abs());
        let solid = [0, 0, half, half, 0, 0, 2_000].map(int).to_vec();
        Op::Place {
            name,
            kind: Name::new(kind).expect("a name"),
            parent: Ref::Node(self.ground),
            at: Spot {
                slot: None,
                position: Vec3::new(at[0] * M, 0, at[1] * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: self.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(12, Value::Array(vec![Value::Array(solid)]))]),
        }
    }

    fn checked(&self, ops: Vec<Op>) -> Checked {
        let edit = Edit {
            claim: None,
            intent: id(0xde, 1),
            actor: Actor::Creator(self.world.creator),
            planned: self.live.version(),
            ops,
        };
        check(edit, &self.live, &self.world).unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail))
    }

    /// The edit of `ops` as the world's checker and its clock take it, `stood` here already of the same file (none: an
    /// edit without the mark), with `bodies` in the world.
    fn edit(
        &mut self,
        ops: Vec<Op>,
        stood: Option<&[Id]>,
        bodies: &[Who],
    ) -> Result<BTreeMap<u64, Id>, Refused> {
        let stood = stood.map(|s| Stood(s.iter().map(|id| (*id, 1)).collect()));
        let checked = self.checked(ops).with_stood(stood, self.world.creator)?;
        let plan = sim::edit::plan(checked, &self.live, Some(self.ground))?;
        sim::edit::commit(&mut self.live, &mut self.minter, &plan, bodies, 0).map(|c| c.names)
    }

    fn standing(&self, at: [i64; 2]) -> Who {
        Who {
            soul: id(0xb0, 1),
            body: id(0xb0, 2),
            pose: Pose {
                frame: Frame {
                    node: self.ground,
                    slot: None,
                },
                position: Vec3::new(at[0] * M, 0, at[1] * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: self.ground,
                    height: 0,
                },
            },
            has: sim::routes::ALL,
            crossing: None,
            rise: None,
            held_at: None,
        }
    }
}

fn name_of<T>(r: Result<T, Refused>) -> &'static str {
    r.map_or_else(|r| r.name, |_| "taken")
}

#[test]
fn things_of_one_file_stand_through_each_other_and_through_nothing_else() {
    let mut v = Village::new();
    let two = |v: &Village| vec![v.block(1, [0, 0], 500), v.block(2, [0, 0], 700)];
    let ops = two(&v);
    assert_eq!(name_of(v.edit(ops.clone(), None, &[])), OVERLAPS, "by hand");
    let first = v.edit(ops, Some(&[]), &[]).expect("both in one edit");
    let here: Vec<Id> = first.values().copied().collect();
    // The next edit of the same file, through what the first brought.
    let next = vec![v.block(1, [0, 0], 600)];
    assert_eq!(name_of(v.edit(next.clone(), None, &[])), OVERLAPS);
    assert_eq!(
        name_of(v.edit(next.clone(), Some(&here[..1]), &[])),
        OVERLAPS,
        "one is not named"
    );
    let third = v.edit(next, Some(&here), &[]).expect("both are named");
    // The creator's own house: whatever else the edit says, that is in the way, and nothing of the edit is placed.
    let own = v
        .edit(vec![v.block(1, [20, 0], 500)], None, &[])
        .expect("clear")[&1];
    let version = v.live.version();
    let onto = vec![v.block(1, [40, 0], 500), v.block(2, [20, 0], 500)];
    let here: Vec<Id> = here.into_iter().chain([third[&1]]).collect();
    let r = v.edit(onto, Some(&here), &[]).expect_err("onto the house");
    assert_eq!((r.name, r.op), (OVERLAPS, Some(1)));
    assert!(
        r.detail.contains(&replica::world_model::show(own)),
        "{}",
        r.detail
    );
    assert_eq!(v.live.version(), version, "nothing of it is placed");
    // A thing of the file that is moved later is moved as any other.
    let to = vec![Op::Move {
        node: Ref::Node(third[&1]),
        at: match v.block(1, [20, 0], 500) {
            Op::Place { at, .. } => at,
            _ => unreachable!("a place"),
        },
    }];
    assert_eq!(name_of(v.edit(to, Some(&here), &[])), OVERLAPS);
}

#[test]
fn a_hill_may_run_over_the_lands_edge_and_no_farther_than_a_little() {
    let mut v = Village::new();
    let at = |v: &Village, x, half| vec![v.block(1, [x, 0], half)];
    let ops = at(&v, 120, 45_000);
    assert_eq!(
        name_of(v.edit(ops.clone(), None, &[])),
        "edit.off-ground",
        "by hand"
    );
    v.edit(ops, Some(&[]), &[])
        .expect("its own point is on the land");
    for (x, half, what) in [
        (140, 500, "its own point is past the edge"),
        (100_000, 500, "far out"),
        (-100, 200_000, "100 m past the edge and more"),
    ] {
        let ops = at(&v, x, half);
        assert_eq!(
            name_of(v.edit(ops, Some(&[]), &[])),
            "edit.off-ground",
            "{what}"
        );
    }
}

#[test]
fn nobody_is_buried_as_it_stood() {
    let mut v = Village::new();
    let who = v.standing([0, 0]);
    let wall = vec![v.block(1, [0, 0], 500)];
    let by_hand = name_of(v.edit(wall.clone(), None, std::slice::from_ref(&who)));
    assert_ne!(by_hand, "taken");
    let marked = name_of(v.edit(wall.clone(), Some(&[]), std::slice::from_ref(&who)));
    assert_eq!(marked, by_hand);
    v.edit(wall, Some(&[]), &[v.standing([10, 0])])
        .expect("beside it");
}

#[test]
fn only_the_worlds_own_creator_says_as_it_stood() {
    let v = Village::new();
    let by = |change: &dyn Fn(&mut Edit)| {
        let mut c = v.checked(vec![v.block(1, [0, 0], 500)]);
        change(&mut c.edit);
        name_of(c.with_stood(Some(Stood::default()), v.world.creator))
    };
    assert_eq!(by(&|_| ()), "taken");
    let no = "edit.not-as-it-stood";
    let operator = replica::operator::of_principal(id(0xaa, 7)).expect("an operator");
    assert_eq!(by(&|e| e.claim = Name::new("c:house")), no, "under a claim");
    assert_eq!(
        by(&|e| e.actor = Actor::Creator(id(0xc1, 3))),
        no,
        "a helper"
    );
    assert_eq!(
        by(&|e| e.actor = Actor::Creator(operator)),
        no,
        "an operator"
    );
    assert_eq!(
        by(&|e| e.actor = Actor::Soul(v.world.creator)),
        no,
        "a Soul"
    );
    // An operator's edit is judged with the operator as the one who may edit: still not as it stood.
    let mut c = v.checked(vec![v.block(1, [0, 0], 500)]);
    c.edit.actor = Actor::Creator(operator);
    assert_eq!(
        name_of(c.clone().with_stood(Some(Stood::default()), operator)),
        no
    );
    assert_eq!(
        name_of(c.with_stood(None, operator)),
        "taken",
        "an edit without it is as before"
    );
}
