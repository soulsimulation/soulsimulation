//! A posture that isn't standing ends with the body's first step on its own legs (#11000): a Soul that sat, knelt or lay
//! down on the ground and walks off is written as standing, by the world, in the tick of that step. A posture is a field
//! an act's effects write, so a walk that writes none left `sit` on a body that was long gone.
//!
//! - **Who has stepped** is the host's to say (`worldd::bodies`): by the drive of its own legs, or over a link it
//!   crosses. A body moved any other way (a passenger, one the world stepped aside) keeps its posture.
//! - **An act that is in this posture keeps it**: while a run of the body's own form lasts that sets the posture the
//!   body has, in any of its stages or at its end (a crawl), the body stays in it.
//! - A body in a place keeps the posture that place holds it in, until its rise writes another.
//!
//! No code here names a kind: a kind with no `posture` field has nothing to write.

use std::collections::BTreeSet;

use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::Audience;

use super::{Forms, sets_of};

/// The value of a `posture` field that says its body stands.
const STAND: &str = "stand";

impl Forms {
    /// The entries that stand up each of `stepped` which its kind's `posture` field says is not standing, at `at`.
    pub fn stood_by_step(&self, tree: &Tree, stepped: &BTreeSet<Id>, at: Micros) -> Vec<Effect> {
        stepped
            .iter()
            .filter_map(|&body| {
                let node = tree.node(tree.handle(body)?)?;
                let &field = self.postures.get(node.kind().as_str())?;
                // a field with no value written is its kind's default: it stands
                let now = node.fields().get(&field)?;
                let Value::Text(word) = now else {
                    return None;
                };
                // `eden:sit` as an act of the body's kind wrote it, `sit` as a seat did: `stand` in the same form
                let (space, plain) = match word.as_str().rsplit_once(':') {
                    Some((space, plain)) => (format!("{space}:"), plain),
                    None => (String::new(), word.as_str()),
                };
                if plain == STAND || self.keeps(body, field, now) {
                    return None;
                }
                let to = Value::Text(Name::new(&format!("{space}{STAND}"))?);
                Some(Effect {
                    envelope: Envelope {
                        sequence: 0,
                        at,
                        cause: Cause::World,
                        actor: Actor::World,
                        audience: Audience::Everyone,
                        node: body,
                    },
                    body: Body::Changes(vec![ChangeRec {
                        change: Change::Set {
                            node: body,
                            field,
                            to,
                            by: None,
                        },
                        rest: Rest::new(),
                    }]),
                    events: None,
                    rest: Rest::new(),
                })
            })
            .collect()
    }

    /// Whether a run of `body`'s own form sets `field` to `now`, what it is, in one of its stages or at its end.
    fn keeps(&self, body: Id, field: u64, now: &Value) -> bool {
        let Some(run) = self.by_body.get(&body).and_then(|r| self.runs.get(r)) else {
            return false;
        };
        let stages = run.long.iter().flat_map(|l| &l.stages.list);
        run.node == body
            && stages
                .map(|s| &s.effects)
                .chain([&run.effects])
                .flat_map(|e| sets_of(e))
                .any(|(f, to)| f == field && to == *now)
    }
}
