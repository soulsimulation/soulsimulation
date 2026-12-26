//! Whether a Soul has wound down (#10989): a public field of its body, so every copy of the world says it, also one made
//! long after it fell asleep. The world alone writes it, in the record whose event says the same word (`souls:idle`,
//! `souls:zombie`, `souls:asleep`, `souls:awake`; `skills::wind_down` decides). Here are only the field and its value.
//!
//! No field: awake, a Soul that never wound down. No change takes a field away, so one that woke holds [`AWAKE`]. A
//! reader takes a state it does not know as awake.

use crate::encode::Value;
use crate::ids::Id;
use crate::sky::{as_int, int};
use crate::time::Micros;
use crate::tree::Tree;
use crate::world_model::Audience;

/// `[state, since]` on a Soul's body: its state ([`AWAKE`], [`IDLE`], [`ZOMBIE`] or [`ASLEEP`]) and the world time, µs,
/// that state began.
pub const F_WIND_DOWN: u64 = 171;
pub const AWAKE: u64 = 0;
pub const IDLE: u64 = 1;
pub const ZOMBIE: u64 = 2;
pub const ASLEEP: u64 = 3;
/// The refusal of an edit that sets [`F_WIND_DOWN`].
pub const REFUSED: &str = "edit.wind-down";

/// [`F_WIND_DOWN`]'s value.
pub fn value(state: u64, since: Micros) -> Value {
    Value::Array(vec![Value::Uint(state), int(since)])
}

/// The state and since when, as a body's [`F_WIND_DOWN`] says it; `None` when it does not read.
pub fn read(v: &Value) -> Option<(u64, Micros)> {
    match v {
        Value::Array(a) => match &a[..] {
            [Value::Uint(state), since] => Some((*state, as_int(since)?)),
            _ => None,
        },
        _ => None,
    }
}

/// What `body` holds of [`F_WIND_DOWN`] in `tree`. `None` where the world says nothing on it: no such node, or one only
/// some may see, which a record to everyone may not change.
pub fn held(tree: &Tree, body: Id) -> Option<Option<Value>> {
    let node = tree.node(tree.handle(body)?)?;
    (node.audience() == Audience::Everyone).then(|| node.fields().get(&F_WIND_DOWN).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_reads_back_and_another_shape_does_not() {
        assert_eq!(read(&value(ASLEEP, 7)), Some((ASLEEP, 7)));
        assert_eq!(read(&value(AWAKE, -7)), Some((AWAKE, -7)));
        for bad in [
            Value::Uint(3),
            Value::Array(vec![Value::Uint(3)]),
            Value::Array(vec![Value::Uint(3), Value::Bytes(vec![1])]),
        ] {
            assert_eq!(read(&bad), None, "{bad:?}");
        }
    }
}
