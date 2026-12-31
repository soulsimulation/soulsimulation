//! #9440: a held load's tick looks once at each thing on its ground, and works none of its geometry out again.
use super::turning::support_tests::board_fixture;
use super::*;
use replica::effects::{Body, Change, ChangeRec, Effect, Envelope, Part, Rest};
use replica::encode::{Value, encode};
use replica::ids::Minter;
use replica::pose::{Frame, Pose, Quat, Support};

/// `more` boxes standing on `carry`'s ground, 500 m from it and farther off, each of its load's kind.
pub(super) fn far_boxes(e: &Engine, tree: &mut Tree, carry: &Carry, more: i64) {
    let far = |k| Vec3::new(500_000_000 + 3_000_000 * k, 0, 0);
    boxes_at(e, tree, carry, (0..more).map(far).collect());
}

/// A box 0.4 m wide both ways and 1.2 m high at each of `places` on `carry`'s ground, of its load's kind.
pub(super) fn boxes_at(e: &Engine, tree: &mut Tree, carry: &Carry, places: Vec<Vec3>) {
    let ground = carry.ground;
    let board = tree.node(tree.handle(carry.board).unwrap()).unwrap();
    let kind = board.kind().clone();
    let mut mint = Minter::new(Scope([0x73; 16]));
    let row = Value::Array([0, 0, 400, 400, 0, 0, 1200].map(Value::Uint).to_vec());
    let creates: Vec<ChangeRec> = (places.into_iter())
        .map(|position| ChangeRec {
            change: Change::Create {
                node: mint.mint().unwrap(),
                kind: kind.clone(),
                pose: Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                },
                audience: replica::world_model::Audience::Everyone,
                fields: BTreeMap::from([(
                    sim::ground::scene::F_SOLIDS,
                    Value::Array(vec![row.clone()]),
                )]),
            },
            rest: Rest::new(),
        })
        .collect();
    if !creates.is_empty() {
        let effect = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 5_000_000,
                cause: Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node: ground,
            },
            body: Body::Changes(creates),
            events: None,
            rest: Rest::new(),
        };
        let part = Value::Map(BTreeMap::from([
            (1, Value::Bytes(e.header.hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ]));
        let part = Part::read(&encode(&part).unwrap()).unwrap();
        tree.commit(&e.header, &part, &e.rules).unwrap();
    }
}

/// The nodes read from the tree in one tick's look at a load held after its partner left, by each of the two
/// functions that take that look, with `more` boxes standing 500 m and farther off.
fn read(more: i64) -> [u64; 2] {
    [false, true].map(|gone| {
        let (mut e, mut tree, c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        let activity = act.target.unwrap();
        let carry = e.carries.remove(&activity).unwrap();
        let ground = carry.ground;
        far_boxes(&e, &mut tree, &carry, more);
        let by = (6_000_000, Actor::World, Cause::World);
        let why = "souls:partner-left";
        // Its lift read the ground.
        sim::activity::carry::Fixed::of(&tree, ground).unwrap();
        tree.reset_reads();
        match gone {
            true => e.gone_down(&c, &mut tree, carry, None, why, by, false),
            false => e.kept_over(&c, &mut tree, carry, None, why, by),
        };
        tree.reads().0
    })
}

#[test]
fn i9440_a_held_loads_tick_does_not_read_the_whole_ground() {
    let (few, many) = (read(0), read(1_000));
    println!("nodes read in a tick: {few:?}, with 1,000 more things {many:?}");
    for (few, many) in few.into_iter().zip(many) {
        assert!(many - few <= 5 * 1_000, "{few} to {many}");
    }
}
