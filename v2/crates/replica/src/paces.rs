//! A world's own paces (#8641): how fast a walk, a jog and a run go in it, on its root node. The world's host sets them
//! (`worldd pace`) and they count from the next start: the world writes the field itself, at the first tick of a start
//! whose paces are not what its root says, so its record says which paces it goes at and since when. A world that was
//! never given any holds no such field and goes at the engine's own (`sim::gaits`). A fork keeps its parent's root, and
//! so its paces. Their bounds are `sim::gaits::Paces`'s; here are only the field and its value.

use crate::encode::Value;
use crate::time::Micros;
use std::collections::BTreeMap;

/// The world's paces, on its root: `{1: [walk, jog, run], 2: since}`, whole mm a second and world time, µs. Written by
/// the world alone; an edit that sets it is refused [`REFUSED`].
pub const F_PACES: u64 = 169;
/// The refusal of an edit that sets [`F_PACES`].
pub const REFUSED: &str = "edit.world-paces";

/// [`F_PACES`]'s value: walk, jog and run, mm a second, since world time `since`.
pub fn value(paces: [u64; 3], since: Micros) -> Value {
    Value::Map(BTreeMap::from([
        (1, Value::Array(paces.map(Value::Uint).to_vec())),
        (2, Value::Uint(u64::try_from(since).unwrap_or(0))),
    ]))
}

/// The walk, jog and run a root's fields name, mm a second: none when it holds no such field, an error when the field
/// does not read as paces.
pub fn read(fields: &BTreeMap<u64, Value>) -> Result<Option<[u64; 3]>, String> {
    let Some(v) = fields.get(&F_PACES) else {
        return Ok(None);
    };
    if let Value::Map(m) = v
        && let Some(Value::Array(a)) = m.get(&1)
        && let [Value::Uint(walk), Value::Uint(jog), Value::Uint(run)] = a[..]
    {
        return Ok(Some([walk, jog, run]));
    }
    Err("a world's paces are {1: [walk, jog, run], 2: since}, whole mm a second".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worlds_paces_read_back_as_written() {
        let of = |v| read(&BTreeMap::from([(F_PACES, v)]));
        assert_eq!(
            of(value([2800, 3200, 4000], 7)),
            Ok(Some([2800, 3200, 4000]))
        );
        assert_eq!(read(&BTreeMap::new()), Ok(None));
        let two = Value::Array(vec![Value::Uint(1400), Value::Uint(2500)]);
        for bad in [Value::Uint(3), Value::Map(BTreeMap::from([(1, two)]))] {
            assert!(of(bad).is_err());
        }
    }
}
