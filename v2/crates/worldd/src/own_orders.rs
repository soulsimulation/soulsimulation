//! What each Soul an agreed activity waits for has ordered for itself, and when (#8136): what was said last counts, so an
//! order given after a yes goes before what was agreed, and one older than the yes gives way to it.
//!
//! The clock mints every intent's id from one counter, so the ids say which of two was said first, over a restart too. A
//! posture its act left behind (a sit on the ground, a lie) has no intent any more: whose act put the body there is
//! remembered here while it is waited for. One it had already when it was first waited for, or as the world started
//! again, counts as older.

use std::collections::{BTreeMap, BTreeSet};

use replica::ids::Id;

/// What a body is at now, as the clock reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct At {
    /// The newest intent of its own that is going on, or waits to begin.
    pub order: Option<Id>,
    /// Whether it sits, kneels, lies or leans by an act of its own, in no place of a thing.
    pub down: bool,
    pub asleep: bool,
}

/// By body, since which intent it is at something of its own; none for one asleep, whom no agreement wakes.
pub type Since = BTreeMap<Id, Option<Id>>;

/// The postures of those waited for.
#[derive(Debug, Default)]
pub struct OwnOrders {
    /// By body, its own last order seen while it is waited for, and, where it is down, the one that put it there: none
    /// for a posture older than that.
    seen: BTreeMap<Id, (Option<Id>, Option<Option<Id>>)>,
}

impl OwnOrders {
    /// Since when each of `waited` is at something of its own, `at` saying what it is at. `newest`: the id the next intent
    /// will have, for an act over before it was seen.
    pub fn look(&mut self, waited: &BTreeSet<Id>, newest: Id, at: impl Fn(Id) -> At) -> Since {
        self.seen.retain(|body, _| waited.contains(body));
        let mut since = Since::new();
        for &body in waited {
            let now = at(body);
            let first = !self.seen.contains_key(&body);
            let (last, down) = self.seen.entry(body).or_default();
            *down = match (now.down, *down) {
                (false, _) => None,
                (true, Some(by)) => Some(by),
                (true, None) if first => Some(None),
                (true, None) => Some(Some(now.order.or(*last).unwrap_or(newest))),
            };
            *last = now.order.or(*last);
            if now.asleep {
                since.insert(body, None);
            } else if let Some(by) = now.order.max(down.flatten()) {
                since.insert(body, Some(by));
            }
        }
        since
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    /// A walk, then a sit on the ground that ends with the body down, seen or not; and one that sat there before.
    #[test]
    fn i8136_a_posture_is_as_old_as_the_act_that_took_it() {
        let (a, b) = (id(1), id(2));
        let waited = BTreeSet::from([a, b]);
        let mut own = OwnOrders::default();
        let down = |order| At {
            order,
            down: true,
            asleep: false,
        };
        let since = own.look(&waited, id(50), |x| match x == a {
            true => At::default(),
            false => down(None),
        });
        assert!(since.is_empty(), "who sat before is free: {since:?}");
        let order = |n| At {
            order: Some(id(n)),
            ..At::default()
        };
        let since = own.look(&waited, id(60), |x| match x == a {
            true => order(55),
            false => down(None),
        });
        assert_eq!(since, Since::from([(a, Some(id(55)))]));
        let since = own.look(&waited, id(61), |x| match x == a {
            true => down(None),
            false => At::default(),
        });
        assert_eq!(since, Since::from([(a, Some(id(55)))]), "down by it");
        let since = own.look(&waited, id(70), |x| match x == a {
            true => At::default(),
            false => At {
                asleep: true,
                ..At::default()
            },
        });
        assert_eq!(since, Since::from([(b, None)]), "up again; and one asleep");
        assert!(own.look(&BTreeSet::new(), id(80), down_none).is_empty());
        assert!(own.seen.is_empty(), "nobody waited for is remembered");
    }

    fn down_none(_: Id) -> At {
        At::default()
    }
}
