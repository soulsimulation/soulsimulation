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
    /// The crew walk `intent` of `body` would lead with its lifted load if it started now, as [`Engine::walked`] reads
    /// that: the crew it names, else the carry whose front `body` is. None for any other walk, and while steps onto
    /// another floor may be taken ([`Engine::through`]).
    pub fn would_lead(&self, intent: Id, body: Id) -> Option<Id> {
        if self.through {
            return None;
        }
        self.marked
            .get(&intent)
            .copied()
            .filter(|a| self.member(*a, body))
            .or_else(|| self.front_of(body))
            .filter(|a| self.carries.get(a).is_some_and(|c| !Carry::lowering(c)))
    }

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
        let a = self.would_lead(intent, body)?;
        let carry = self.carries.get(&a)?;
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

#[cfg(test)]
mod tests {
    use replica::ids::Id;
    use replica::pose::{Frame, Support};
    use replica::world_model::show;
    use sim::controller::Joint;

    use super::super::turning::support_tests::fixture;
    use super::super::{Led, WORDS_MOST};

    /// #8784: a walk that began on a way with no step onto another floor and meets one only as it runs (the world
    /// changed under it) is held there: the joint, given its front's next step onto another node, takes no step of the
    /// crew, and the walk's refusal (`souls:crew-held-up`) names the member and both nodes, the load still held. The
    /// refusal at the ask ([`super::Engine::way_leaves_floor`]) is no part of it.
    #[test]
    fn i8784_a_walk_that_meets_another_floor_only_as_it_runs_is_held_and_told_why() {
        let (mut e, tree, c, act) = fixture(None, 400_000);
        let a = act.target.unwrap();
        e.led.insert(
            a,
            Led {
                front: act.body,
                walk: act.id,
                turn: None,
                from: 0,
                goal: None,
                out: 0,
                out_from: 0,
            },
        );
        let was = *c.body(act.body).unwrap();
        let ground = sim::index::place_of(&was).0;
        // Any node that is not the one it stands on: its next step would stand it there.
        let other: Id = act.id;
        assert_ne!(other, ground);
        let mut next = was;
        next.pose.frame = Frame {
            node: other,
            slot: None,
        };
        next.pose.support = Support::Surface {
            surface: other,
            height: 0,
        };
        next.pose.position.z += 50_000;
        let path = |b: Id| (b == was.id).then_some([was, next]);
        let track = e.carries[&a].track.clone();
        let now = 5_050_000;
        let versions = sim::ground::Versions::default();
        let admitted = e.joint(&tree, &versions).admit(a, now, &c, &path);
        assert!(!admitted, "the crew takes no step");
        assert_eq!(e.crossing.get(&a), Some(&(was.id, ground, other)));
        assert_eq!(e.carries[&a].track, track, "no step of the load");
        assert!(e.carries[&a].staged.is_none(), "none staged");
        let held = e.held_up(&c, &tree, now, |b| (b == act.body).then_some(act.id));
        let [(crew, walk, words)] = held.as_slice() else {
            panic!("one walk held: {held:?}");
        };
        assert_eq!((*crew, *walk), (a, act.id));
        assert!(
            words.contains(&format!(
                "{} would step from {} onto {}, another floor",
                show(was.id),
                show(ground),
                show(other)
            )),
            "{words}"
        );
        assert!(words.contains("; still held; "), "{words}");
        assert!(words.len() <= WORDS_MOST, "{words}");
        assert!(e.carries.contains_key(&a), "its load still held");
        assert_eq!(*c.body(act.body).unwrap(), was, "nobody moved");
    }
}
