//! Effects for a view, written by hand.

use replica::effects::*;
use replica::ids::Id;
use replica::world_model::Audience;

pub fn effect(
    sequence: u64,
    node: Id,
    actor: Actor,
    changes: Vec<Change>,
    events: Option<Vec<Event>>,
) -> Effect {
    Effect {
        envelope: Envelope {
            sequence,
            at: 1_000_000 * (sequence as i64 + 1),
            cause: Cause::World,
            actor,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        ),
        events,
        rest: Rest::new(),
    }
}
