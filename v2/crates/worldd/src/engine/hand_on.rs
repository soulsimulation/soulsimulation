//! #10932: what an act's step offers ([`sim::forms::Offered`]) is made here the give of the Soul whose act it was: the
//! ordinary offer, asked as if its client had sent it, so everything after it (the yes, the no, the lapse, the reach, the
//! free hand) is the give's own (`sim::activity::offer`). Nothing here moves a thing.

use std::collections::BTreeMap;

use replica::encode::Value;
use replica::ids::Id;
use replica::time::Micros;
use replica::tree::Tree;
use sim::forms::Offered;

use super::{Act, Engine, Verb};

impl Engine {
    /// The give of what the step `o` offered, to those it may ask now ([`sim::activity::Activities::may_be_handed`]),
    /// where the giver stands. With nobody to ask there is none: the act it came from is done all the same.
    pub fn give_of_step(&self, live: &Tree, o: &Offered, now: Micros) -> Option<Act> {
        let asked = (self.activities).may_be_handed(o.giver, o.asked.clone(), now);
        if asked.is_empty() {
            return None;
        }
        let ground = live.node(live.handle(o.giver)?)?.parent()?;
        let (kind, role) = self.activities.give_kind()?;
        let asked = asked.into_iter().map(Id::to_value).collect();
        Some(Act {
            id: o.intent,
            soul: o.soul,
            body: o.giver,
            verb: Verb::Offer,
            target: Some(ground),
            params: BTreeMap::from([
                (1, Value::Text(kind)),
                (2, Value::Text(role)),
                (3, Value::Array(asked)),
                (4, o.thing.to_value()),
            ]),
        })
    }

    /// That give is made: it counts while its giver and whoever takes it are in the roles of the step `o`.
    pub fn give_made(&mut self, o: Offered) {
        self.activities.give_within(o.intent, o.within);
    }
}
