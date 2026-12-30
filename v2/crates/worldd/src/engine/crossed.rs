//! #12146: two who offer each other something at the same moment. The rules are the offers'
//! (`sim::activity::offer`); here is what an act is by them: the same activity offered back is a yes to the offer open
//! already, and a yes knows which offer of its own ends with it.

use std::collections::BTreeSet;

use replica::activity::ActivityKind;
use replica::effects::{Refusal, read_id};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::moves::Move;
use replica::time::Micros;
use replica::world_model::show;
use sim::activity::Activities;

use super::{Act, Engine, Verb, is_carry, param_kind, param_name};

/// An offer as the yes it is, and who made the offer it says yes to.
pub(super) struct Back {
    pub yes: Act,
    pub asker: Id,
}

impl Back {
    /// Why the yes is refused, said to one who sent an offer.
    pub fn refused(&self, r: Refusal) -> Refusal {
        Refusal {
            name: r.name,
            detail: format!(
                "{} has offered you the same, so yours is a yes to it: {}",
                show(self.asker),
                r.detail
            ),
        }
    }
}

/// Whether an activity of `kind` goes on until somebody leaves it: a dance, a hold, one that has no movements of its own.
/// One whose movements all end is over with them.
fn goes_on(kind: &ActivityKind, library: &[Move]) -> bool {
    let mut moves = kind.roles.iter().flat_map(|r| r.moves()).peekable();
    let holds = |name: &Name| {
        let mut all = library.iter();
        all.any(|m| m.name == *name && m.phases.iter().any(|p| p.held))
    };
    kind.beat || moves.peek().is_none() || moves.any(holds)
}

impl Engine {
    /// The yes that offer `a` is, when the one it asks, and nobody else, has the same offer open to its body. A carry's
    /// offer names no load, so two of them may mean two things, and a give is its own: these are none.
    pub(super) fn offered_back(&self, a: &Act, now: Micros) -> Option<Back> {
        if a.verb != Verb::Offer || a.params.contains_key(&4) {
            return None;
        }
        let kind = param_kind(&a.params, 1, "kind").ok()?;
        let role = param_name(&a.params, 2, "role").ok()?;
        let Some(Value::Array(asked)) = a.params.get(&3) else {
            return None;
        };
        let asked: BTreeSet<Id> = asked.iter().filter_map(|v| read_id(v).ok()).collect();
        let mut others = asked.into_iter().filter(|b| *b != a.body);
        let (Some(asker), None) = (others.next(), others.next()) else {
            return None;
        };
        if is_carry(&self.rules, kind.as_str()) {
            return None;
        }
        let what = (&kind, &role, a.target?);
        let offer = (self.activities).offered_back(what, a.body, asker, now)?;
        let yes = Act {
            verb: Verb::Accept,
            target: Some(offer),
            params: Default::default(),
            ..a.clone()
        };
        Some(Back { yes, asker })
    }
}

/// The offers of `body` that end with its yes to `offer`: none where what it joins is over by itself.
pub(super) fn over_with(e: &Activities, library: &[Move], offer: Id, body: Id) -> Vec<Id> {
    let lasts = e.offered(offer).is_some_and(|(k, _)| goes_on(k, library));
    lasts
        .then(|| e.ends_with_yes(offer, body))
        .unwrap_or_default()
}
