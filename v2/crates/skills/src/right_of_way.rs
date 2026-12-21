//! Right of way (#9192): which of two parties that meet where neither can go round goes first. A party is a body and
//! those it moves as one with (`Host::party`: two hand in hand, the carriers of one load); the one of them that walks
//! leads and decides for all, so a party gives way together or not at all.
//!
//! The order is strict and read from facts both parties see, so of any two exactly one gives way:
//! 1. a party being carried across a link, or let in by it, goes first;
//! 2. then one that carries a load together goes before one with free hands;
//! 3. then one with a walk goes before one with none;
//! 4. then the party with the lowest id goes.
//!
//! Integers and ids only.

use replica::ids::Id;

/// What both sides of a meeting see of one party.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// One of it is carried across a link, or is the body its link lets in.
    pub crossing: bool,
    /// Its bodies carry a load together.
    pub carries: bool,
    /// It has a walk: it came toward the other, or leads a walk now.
    pub walks: bool,
    /// The lowest id among its bodies.
    pub id: Id,
}

impl Standing {
    /// Lower goes first.
    fn rank(&self) -> (bool, bool, bool, Id) {
        (!self.crossing, !self.carries, !self.walks, self.id)
    }
}

/// Whether party `a` goes before party `b`. Two parties never share their lowest id, so for any two exactly one of
/// `goes_first(a, b)` and `goes_first(b, a)` holds.
pub fn goes_first(a: Standing, b: Standing) -> bool {
    a.rank() < b.rank()
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    fn id(n: u64) -> Id {
        Id::new(Scope([5; 16]), n).expect("an id")
    }

    fn party(n: u64) -> Standing {
        Standing {
            crossing: false,
            carries: false,
            walks: true,
            id: id(n),
        }
    }

    /// Of any two parties exactly one goes first, whatever each is doing.
    #[test]
    fn c9192_the_order_is_strict() {
        let all: Vec<Standing> = (0..16u64)
            .map(|k| Standing {
                crossing: k & 1 != 0,
                carries: k & 2 != 0,
                walks: k & 4 != 0,
                id: id(1 + (k >> 3)),
            })
            .collect();
        for a in &all {
            for b in all.iter().filter(|b| b.id != a.id) {
                assert_ne!(goes_first(*a, *b), goes_first(*b, *a), "{a:?} {b:?}");
            }
        }
    }

    /// Carried across a link first, then a load, then a walk, then the lower id.
    #[test]
    fn c9192_a_crossing_then_a_load_then_a_walk_then_the_lower_id() {
        let crossing = Standing {
            crossing: true,
            walks: false,
            ..party(9)
        };
        let crew = Standing {
            carries: true,
            ..party(8)
        };
        let still = Standing {
            walks: false,
            ..party(1)
        };
        assert!(goes_first(crossing, crew));
        assert!(goes_first(crew, party(2)));
        assert!(goes_first(party(7), still));
        assert!(goes_first(party(2), party(3)));
        // Two crews: the party with the lowest id, never both.
        let other = Standing {
            carries: true,
            ..party(4)
        };
        assert!(goes_first(other, crew) && !goes_first(crew, other));
    }
}
