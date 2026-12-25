//! An operator of a site edits its worlds beside each world's creator, under an id of its own, so that a world's log
//! says for ever that an operator made an edit and never that the creator did.
//!
//! The id is a creator's kind of actor ([`Actor::Creator`]), as a claim's helper has, so an engine or a client that
//! knows no operators reads the log as it reads a helper's or an earlier creator's edits. Which it is, its counter says:
//!
//! - below 2^44: a principal's own (an account's is 0);
//! - from 2^44, 40 random bits: a creator's helper ([`HELPERS`], the gateway's `/v2/creator-helper`);
//! - from [`OPERATORS`] (2^45), the principal's counter added: that principal as an operator of the site.
//!
//! Nothing counts up from one part into another: a principal is made with counter 0 and never counted on, a helper's
//! number is drawn whole, and [`of_principal`] refuses a counter that is no principal's own. Whether somebody is an
//! operator now is not said here: the site's directory says that (`directoryd::accounts::operators`).

use crate::effects::Actor;
use crate::ids::Id;

/// Where the counters of creators' helpers start: 40 bits from here.
pub const HELPERS: u64 = 1 << 44;
/// Where the counters of operators start: a principal's own counter from here.
pub const OPERATORS: u64 = 1 << 45;

const _: () = assert!(HELPERS + (1 << 40) <= OPERATORS);
const _: () = assert!(OPERATORS + HELPERS <= crate::ids::COUNTER_LIMIT);

/// The id `principal` edits under as an operator; `None` for an id that is no principal's own (a helper's, or an
/// operator's already).
pub fn of_principal(principal: Id) -> Option<Id> {
    let own = principal.counter() < HELPERS;
    own.then(|| Id::new(principal.scope(), OPERATORS + principal.counter()))
        .flatten()
}

/// The principal that edits under `id`, when `id` is an operator's.
pub fn principal_of(id: Id) -> Option<Id> {
    let own = id.counter().checked_sub(OPERATORS)?;
    (own < HELPERS).then(|| Id::new(id.scope(), own)).flatten()
}

/// Whether `id` is an operator's.
pub fn is(id: Id) -> bool {
    principal_of(id).is_some()
}

/// Whether `actor` is an operator of the site.
pub fn acts(actor: Actor) -> bool {
    matches!(actor, Actor::Creator(id) if is(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{COUNTER_LIMIT, Scope};

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    #[test]
    fn an_operator_id_is_its_principals_alone_and_reads_back() {
        for n in [0, 1, 12_345, HELPERS - 1] {
            let op = of_principal(id(n)).unwrap();
            assert!(is(op) && acts(Actor::Creator(op)));
            assert_eq!(principal_of(op), Some(id(n)));
            assert!(!is(id(n)) && !acts(Actor::Creator(id(n))));
            // A Soul is none, whatever its number.
            assert!(!acts(Actor::Soul(op)));
        }
    }

    #[test]
    fn no_creator_helper_or_operator_makes_an_operator_id() {
        // Every number a helper can draw: 2^44 and 40 bits.
        for bits in [0, 1, (1u64 << 40) - 1] {
            assert!(!is(id(HELPERS + bits)));
            assert_eq!(of_principal(id(HELPERS + bits)), None);
        }
        // An operator is not made one again, nor is a number above.
        assert_eq!(of_principal(of_principal(id(0)).unwrap()), None);
        assert_eq!(of_principal(id(COUNTER_LIMIT - 1)), None);
        assert!(!is(id(OPERATORS - 1)));
        assert!(!is(id(OPERATORS + HELPERS)));
        assert!(!is(id(COUNTER_LIMIT - 1)));
    }
}
