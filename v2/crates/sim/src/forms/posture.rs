//! A posture that isn't standing ends with the body's first step on its own legs (#11000): a Soul that sat, knelt or lay
//! down on the ground and walks off is written as standing, by the world, in the tick of that step. A posture is a field
//! an act's effects write, so a walk that writes none left `sit` on a body that was long gone.
//!
//! - **Who has stepped** is the host's to say (`worldd::bodies`): by the drive of its own legs, or over a link it
//!   crosses. A body moved any other way (a passenger, one the world stepped aside) keeps its posture.
//! - **An act keeps the posture it set**: while a run of the body's own form lasts that put it in the posture it has, in
//!   a stage that is over (a crawl: down on its knees, then along), the body stays in it.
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

use super::amounts::of_kind;
use super::{Forms, sets_of};

/// The value of a `posture` field that says its body stands.
const STAND: &str = "stand";

#[cfg(test)]
mod tests;

impl Forms {
    /// Of [`Forms::goal_walks`], the bodies whose act leaves them standing where they went (#12142). One that ends in another
    /// posture (a lean) is made at the side of its thing.
    pub fn goes_there(&self, tree: &Tree) -> BTreeSet<Id> {
        let goals = self.goal_walks();
        let stands = |fr: &&super::FormRun| match self.leaves_it(tree, fr) {
            Some(Value::Text(word)) => word.as_str().rsplit(':').next() == Some(STAND),
            _ => true,
        };
        (self.runs.values())
            .filter(|fr| goals.contains(&fr.body))
            .filter(stands)
            .map(|fr| fr.body)
            .collect()
    }

    /// The entries that stand up each of `stepped` which its kind's `posture` field says is not standing, at `at`.
    pub fn stood_by_step(&self, tree: &Tree, stepped: &BTreeSet<Id>, at: Micros) -> Vec<Effect> {
        // The bodies of a world are of one kind or a few: a kind is looked up when it isn't the one before.
        let mut known: Option<(Name, Option<u64>)> = None;
        stepped
            .iter()
            .filter_map(|&body| {
                let node = tree.node(tree.handle(body)?)?;
                let kind = node.kind();
                if known.as_ref().is_none_or(|(k, _)| k != kind) {
                    let field = of_kind(&self.postures, kind.as_str()).copied();
                    known = Some((kind.clone(), field));
                }
                let field = known.as_ref()?.1?;
                // a field with no value written is its kind's default: it stands
                let now = node.fields().get(&field)?;
                let Value::Text(word) = now else {
                    return None;
                };
                // `eden:sit` as an act of the body's kind wrote it, `sit` as a seat did: `stand` in the same form
                let word = word.as_str();
                let (space, plain) = word.split_at(word.rfind(':').map_or(0, |i| i + 1));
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

    /// Whether the `posture` field of `body`'s kind says that it does not stand.
    pub fn is_down(&self, tree: &Tree, body: Id) -> bool {
        let read = || {
            let node = tree.node(tree.handle(body)?)?;
            let field = of_kind(&self.postures, node.kind().as_str())?;
            let Value::Text(word) = node.fields().get(field)? else {
                return None;
            };
            Some(word.as_str().rsplit(':').next() != Some(STAND))
        };
        read().unwrap_or(false)
    }

    /// Whether the run `body` is in put it in the posture it has: a stage of its own form that is over set `field` to
    /// `now`. What an act sets only at its end (a walk to a place, then a sit) it has not set yet.
    fn keeps(&self, body: Id, field: u64, now: &Value) -> bool {
        let Some(run) = self.by_body.get(&body).and_then(|r| self.runs.get(r)) else {
            return false;
        };
        let Some(long) = run.long.as_ref().filter(|_| run.node == body) else {
            return false;
        };
        (long.stages.list[..long.at].iter())
            .rev()
            .find_map(|s| sets_of(&s.effects).into_iter().find(|(f, _)| *f == field))
            .is_some_and(|(_, to)| to == *now)
    }
}
