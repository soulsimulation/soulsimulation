//! #8920: what an engine act names, for the one hiding rule (`crate::closed::Closed::sight`, asked by the clock at
//! intake and each time the act runs). A thing named that is kept from the asker's Soul in a closed container, or is
//! not in the world, ends the act as a thing not in the world. Letting go is never asked of one who has a part in it:
//! a member's leave, set-down or turn, a decline by one who was asked, steering by one aboard, and what a member's own
//! crew holds (the part a lone holder unseats to lay it down, the part a crew lowers). Anyone else is asked (#8969).

use super::{Act, Verb};
use replica::effects::read_id;
use replica::encode::Value;
use replica::ids::Id;

impl Verb {
    /// Whether the act only lets go of what its asker has a part in, or moves on the spot what its crew holds: never
    /// refused to one who has that part, whoever's the thing or the place is. A leave does too, but has its own way, by
    /// the join it takes back (`Engine::leave_join`); steering is a use.
    pub(crate) fn lets_go(self) -> bool {
        matches!(
            self,
            Verb::SetDown
                | Verb::Lower
                | Verb::Unseat
                | Verb::Turn
                | Verb::Decline
                | Verb::Land
                | Verb::Stop
        )
    }
}

impl Act {
    /// The things this act names that the hiding rule is asked of: those its parameters give, in order, then the node
    /// it is aimed at. `held` is what the act's crew holds when its asker is a member of it (`Engine::held_by_crew_of`),
    /// `None` for anyone else: a member is never asked about what its own crew holds, nor, to lay it down (a lower, an
    /// unseat), about its own crew. `free`: the asker has a part in what the act is aimed at (a member, one asked, one
    /// aboard), so an act that lets go of it names nothing.
    pub(crate) fn named(&self, held: Option<&[Id]>, free: bool) -> (Vec<Id>, Option<Id>) {
        let id = |k: u64| self.params.get(&k).and_then(|v| read_id(v).ok());
        let ids = |k: u64| match self.params.get(&k) {
            Some(Value::Array(v)) => v.iter().filter_map(|x| read_id(x).ok()).collect(),
            _ => Vec::new(),
        };
        let own = |t: &Id| held.is_some_and(|h| h.contains(t));
        let (given, aimed): (Vec<Id>, Option<Id>) = match self.verb {
            // A lift's or a take's load; a goal's bay and its load (3), whose kind its slot is judged by.
            Verb::Lift | Verb::Take => (id(1).into_iter().collect(), self.target),
            Verb::Goal => (id(1).into_iter().chain(id(3)).collect(), self.target),
            // The place an activity is proposed or offered at; the activity joined or started, the offer accepted.
            Verb::Propose | Verb::Offer | Verb::Join | Verb::Accept | Verb::Start => {
                (Vec::new(), self.target)
            }
            // Where a part is put (1) and the parts it joins (4).
            Verb::Put => (
                id(1)
                    .into_iter()
                    .chain(ids(4))
                    .filter(|t| !own(t))
                    .collect(),
                self.target,
            ),
            // The part raised (1), and the bay whose slot it is raised into (4).
            Verb::Raise => (
                id(1).into_iter().chain(id(4)).filter(|t| !own(t)).collect(),
                self.target,
            ),
            // Laying down: a part the crew does not hold yet is asked; its own crew never.
            Verb::Lower | Verb::Unseat => (
                id(1).into_iter().filter(|t| !own(t)).collect(),
                self.target.filter(|_| held.is_none()),
            ),
            // Letting go, and steering: asked only of one with no part in it (#8969).
            Verb::Decline
            | Verb::Leave
            | Verb::SetDown
            | Verb::Steer
            | Verb::Land
            | Verb::Stop
            | Verb::Turn => (Vec::new(), self.target.filter(|_| !free)),
        };
        (given, aimed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;
    use std::collections::BTreeMap;

    fn id(n: u64) -> Id {
        Id::new(Scope([0x89; 16]), n).unwrap()
    }

    fn act(verb: Verb, params: &[(u64, Value)]) -> Act {
        Act {
            id: id(1),
            soul: id(2),
            body: id(3),
            verb,
            target: Some(id(10)),
            params: params.iter().cloned().collect::<BTreeMap<_, _>>(),
        }
    }

    /// Letting go names nothing for one who has a part in what it is aimed at: a leave, a decline, a crew's set-down
    /// and turn, steering. (#8969) Anyone else names what the act is aimed at, and nothing its parameters give.
    #[test]
    fn i8969_letting_go_is_asked_only_of_one_with_no_part_in_it() {
        for verb in [
            Verb::Leave,
            Verb::Decline,
            Verb::SetDown,
            Verb::Turn,
            Verb::Steer,
            Verb::Land,
            Verb::Stop,
        ] {
            let a = act(verb, &[(1, id(20).to_value())]);
            assert_eq!(a.named(None, true), (Vec::new(), None), "{verb:?}");
            assert_eq!(a.named(Some(&[]), true), (Vec::new(), None), "{verb:?}");
            assert_eq!(a.named(None, false), (Vec::new(), Some(id(10))), "{verb:?}");
            // A leave has its own way, and steering is a use.
            let own_way = matches!(verb, Verb::Leave | Verb::Steer);
            assert_eq!(verb.lets_go(), !own_way, "{verb:?}");
        }
    }

    /// A holder's unseat or lower of the part its crew holds (how a lone holder lays it down) names nothing, so it is
    /// never refused for a thing out of sight; of a part its crew does not hold, that part; by one who is no member,
    /// the part and the crew.
    #[test]
    fn i8920_a_holders_unseat_and_lower_of_its_own_part_stay_free() {
        let part = id(20);
        for verb in [Verb::Unseat, Verb::Lower] {
            let a = act(verb, &[(1, part.to_value())]);
            assert_eq!(a.named(Some(&[part]), true), (Vec::new(), None), "{verb:?}");
            assert_eq!(
                a.named(Some(&[id(21)]), true),
                (vec![part], None),
                "{verb:?}"
            );
            assert_eq!(a.named(None, false), (vec![part], Some(id(10))), "{verb:?}");
            // With no part named it lowers what the crew holds.
            assert_eq!(
                act(verb, &[]).named(Some(&[part]), true),
                (Vec::new(), None),
                "{verb:?}"
            );
        }
    }

    /// A put names its place and the parts it joins, never the part its crew carries; a raise its part; a join, an
    /// accept and a start what they aim at.
    #[test]
    fn i8920_a_put_a_raise_and_a_join_name_what_they_use() {
        let (bay, a, b, load) = (id(30), id(31), id(32), id(33));
        let joins = Value::Array(vec![a.to_value(), b.to_value(), load.to_value()]);
        let put = act(
            Verb::Put,
            &[(1, bay.to_value()), (2, Value::Uint(1)), (4, joins)],
        );
        assert_eq!(
            put.named(Some(&[load]), true),
            (vec![bay, a, b], Some(id(10)))
        );
        assert_eq!(
            put.named(None, false),
            (vec![bay, a, b, load], Some(id(10)))
        );
        let raise = act(Verb::Raise, &[(1, load.to_value())]);
        assert_eq!(raise.named(Some(&[]), true), (vec![load], Some(id(10))));
        assert_eq!(raise.named(Some(&[load]), true), (Vec::new(), Some(id(10))));
        // Raised into a slot: the bay too.
        let slot = (5, Value::Uint(1));
        let into = act(
            Verb::Raise,
            &[(1, load.to_value()), (4, bay.to_value()), slot],
        );
        assert_eq!(into.named(Some(&[]), true), (vec![load, bay], Some(id(10))));
        assert_eq!(into.named(Some(&[load]), true), (vec![bay], Some(id(10))));
        for verb in [Verb::Join, Verb::Accept, Verb::Start] {
            let named = act(verb, &[(1, id(40).to_value())]).named(None, false);
            assert_eq!(named, (Vec::new(), Some(id(10))), "{verb:?}");
        }
    }

    /// As before (#8901): a lift's and a take's load, a goal's bay and load, a proposal's and an offer's place.
    #[test]
    fn i8920_a_lift_a_take_and_a_goal_name_what_they_did() {
        let (x, y) = (id(50), id(51));
        for verb in [Verb::Lift, Verb::Take] {
            let a = act(verb, &[(1, x.to_value()), (3, y.to_value())]);
            assert_eq!(
                a.named(Some(&[x]), true),
                (vec![x], Some(id(10))),
                "{verb:?}"
            );
        }
        let goal = act(Verb::Goal, &[(1, x.to_value()), (3, y.to_value())]);
        assert_eq!(goal.named(None, false), (vec![x, y], Some(id(10))));
        for verb in [Verb::Propose, Verb::Offer] {
            assert_eq!(
                act(verb, &[]).named(None, false),
                (Vec::new(), Some(id(10)))
            );
        }
    }
}
