//! #8784: a crew's walk whose way leaves the floor it carries on is refused when it is asked.
//!
//! A crew carries on the floor it stands on: a member's step onto another node is never taken, and a walk that meets
//! one is held there ([`Engine::held_up`], `souls:crew-held-up`). A walk whose way is known to leave that floor as it is
//! asked is not started at all, so no crew walks to a door only to be held at it. A walk that already runs and meets
//! such a step only then (the world changed under it) is held as before.
use replica::effects::Refusal;
use replica::ids::Id;
use replica::world_model::show;
use sim::activity::carry::Carry;

use super::{Engine, bounded, refusal};

/// A crew's walk that was not started: its way leaves the floor the crew carries on.
pub const WAY_LEAVES_FLOOR: &str = "carry-way-leaves-floor";

impl Engine {
    /// Walk `intent` of `body`, about to start on a way whose first link between two floors is `crossing` (the link
    /// and the floors of its ends, as planned now): its refusal when it would lead a crew with a lifted load, as
    /// [`Engine::walked`] reads that (the crew it names, else the carry whose front `body` is), from the floor that
    /// crew carries on. The walk is forgotten here and is not to be started; the crew stands as it stood, its load
    /// held, a walk it was already on going on. The words name the link and the floor beyond it, and what the load can
    /// do where it is: be set down, or be carried to a point whose way stays on its floor. None while steps onto
    /// another floor may be taken ([`Engine::through`]): the joint judges each then.
    pub fn way_leaves_floor(
        &mut self,
        intent: Id,
        body: Id,
        crossing: (Id, [Id; 2]),
    ) -> Option<Refusal> {
        if self.through {
            return None;
        }
        let a = self
            .marked
            .get(&intent)
            .copied()
            .filter(|a| self.member(*a, body))
            .or_else(|| self.front_of(body))?;
        let carry = self.carries.get(&a).filter(|c| !Carry::lowering(c))?;
        let (link, floors) = crossing;
        let on = carry.ground;
        let onto = match (floors[0] == on, floors[1] == on) {
            (true, false) => floors[1],
            (false, true) => floors[0],
            _ => return None,
        };
        let words = format!(
            "the way there goes by {} onto {}, another floor; a crew carries on the floor it stands on: not started, {} \
             still held; next: carry set-down {}, or carry to {} a point reached without leaving {}",
            show(link),
            show(onto),
            show(carry.board),
            show(a),
            show(a),
            show(on)
        );
        self.marked.remove(&intent);
        self.outs.remove(&intent);
        Some(refusal(WAY_LEAVES_FLOOR, bounded(words)))
    }
}
