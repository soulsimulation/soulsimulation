//! #8824 (R96): a creator's change near a Soul goes through `sim::edit` as the world commits it, and the hub's notice
//! (stream item 11) keeps a public thing under a private one to itself: a lamp placed in a private room 5 m off is no
//! one's news, and no notice tells that the room is there.

use std::collections::BTreeMap;

use replica::edit::{Edit, Op, Ref, Spot};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest, schema_hash,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::views::Level;
use replica::world_model::Audience;
use worldd::views::subscription::{Hub, Kind, Request, Scope as Sub};

const M: i64 = 1_000_000;

struct Built {
    live: replica::apply::Replica,
    world: replica::edit::World,
    ground: Id,
    kind: Name,
    minter: replica::ids::Minter,
}

fn built() -> Built {
    let generated = testworld::generate(1, 0).unwrap();
    let imp = import_eden::load(&generated.text).unwrap();
    let root = imp.nodes["world"];
    let kind = Name::new(&imp.kinds["testworld-box@1"]).unwrap();
    let h = Header::read(
        &encode(&Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"creator-notice/1").to_bytes()),
            ),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(vec![Value::Text(kind.clone())])),
            (7, Value::Array(vec![])),
        ])))
        .unwrap(),
    )
    .unwrap();
    let next = imp.tree.next();
    Built {
        live: replica::apply::Replica::restored(h, imp.tree, next),
        world: replica::edit::World {
            creator: Id::new(Scope([0x99; 16]), 1).unwrap(),
            kinds: imp.rules.kinds,
        },
        ground: imp.nodes["ground"],
        kind,
        minter: replica::ids::Minter::new(Scope([0x5a; 16])),
    }
}

impl Built {
    /// One edit of the creator, committed as the world commits it; its part.
    fn edit(&mut self, n: u64, ops: Vec<Op>) -> std::sync::Arc<Part> {
        let checked = replica::edit::check(
            Edit {
                claim: None,
                intent: Id::new(Scope([0xde; 16]), n).unwrap(),
                actor: Actor::Creator(self.world.creator),
                planned: self.live.version(),
                ops,
            },
            &self.live,
            &self.world,
        )
        .expect("the edit checks");
        let plan = sim::edit::plan(checked, &self.live, Some(self.ground)).expect("the edit plans");
        sim::edit::commit(&mut self.live, &mut self.minter, &plan, &[], 0)
            .expect("the edit commits")
            .part
    }
    fn place(&self, name: u64, parent: Ref, x: i64, audience: Audience) -> Op {
        Op::Place {
            name,
            kind: self.kind.clone(),
            parent,
            at: Spot {
                slot: None,
                position: Vec3::new(x, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: self.ground,
                    height: 0,
                },
            },
            audience,
            fields: BTreeMap::new(),
        }
    }
}

#[test]
fn a_public_thing_placed_in_a_private_room_by_a_real_edit_is_not_told() {
    let mut w = built();
    let mut hub = Hub::new();
    hub.seed(w.live.tree());
    // A Soul's body on the ground at the origin, as the world enters one (the hub reads only the log).
    let body = Id::new(Scope([0x5b; 16]), 1).unwrap();
    let pinned = Name::new(&format!("souls:body@1220{}", "00".repeat(32))).unwrap();
    let e = Effect {
        envelope: Envelope {
            sequence: w.live.version(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: w.ground,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Create {
                node: body,
                kind: pinned,
                pose: Pose {
                    frame: Frame {
                        node: w.ground,
                        slot: None,
                    },
                    position: Vec3::new(0, 0, 0),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: w.ground,
                        height: 0,
                    },
                },
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    hub.tick(&Part::of_effects(w.live.header().hash().to_bytes(), vec![e]).unwrap())
        .unwrap();
    let s = hub
        .subscribe(Request {
            scopes: vec![Sub::Follow(body)],
            level: Level::Full,
            budget: 1_000_000,
        })
        .unwrap();
    let told = |hub: &mut Hub| {
        hub.drain(s)
            .into_iter()
            .filter(|o| o.kind == Kind::Edited)
            .count()
    };
    hub.drain(s);
    // An open thing 3 m off: told, so the Soul is near and following.
    let open = w.place(1, Ref::Node(w.ground), 3 * M, Audience::Everyone);
    hub.tick(&w.edit(1, vec![open])).unwrap();
    assert_eq!(told(&mut hub), 1, "an open thing near is told");
    // A private room 5 m off, and a public lamp placed in it, in one edit and then in another.
    let other = Id::new(Scope([0x77; 16]), 1).unwrap();
    let room = w.place(1, Ref::Node(w.ground), 5 * M, Audience::Of(other));
    let part = w.edit(2, vec![room]);
    hub.tick(&part).unwrap();
    assert_eq!(told(&mut hub), 0, "a private room is no one's news");
    let room_id = part
        .effects
        .iter()
        .find_map(|e| match &e.body {
            Body::Changes(cs) => cs.iter().find_map(|c| match &c.change {
                Change::Create { node, .. } => Some(*node),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let lamp = w.place(1, Ref::Node(room_id), 0, Audience::Everyone);
    let part = w.edit(3, vec![lamp]);
    assert!(
        part.effects
            .iter()
            .all(|e| e.envelope.audience == Audience::Everyone),
        "the lamp's own entry is public"
    );
    hub.tick(&part).unwrap();
    assert_eq!(
        told(&mut hub),
        0,
        "a public lamp in the private room is not told"
    );
}
