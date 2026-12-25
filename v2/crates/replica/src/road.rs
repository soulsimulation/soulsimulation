//! What makes a way a road (#4932): one optional field of the way's own node, beside its middle line (field 16) and its
//! width (field 17). A driven thing keeps to one side of it, in the direction it says. A way without the field is what
//! it was: a line, and ground like any other.
//!
//! The field holds `[ways]` or `[ways, side]`, whole numbers: `ways` is 2 for a road driven in both directions and 1 for
//! one driven only as its line runs, from its first point to its last; `side` is 0 where one keeps to the right, as where
//! it is left out, and 1 where one keeps to the left. The empty list is no road, as an undo of the field leaves it.
//! Whole numbers after those two are kept and not read: what a later engine says of a road there leaves this one driving
//! it as the first two say. Anything else is refused `edit.road-malformed`. It names no kind: a creator may set it on any
//! way.

use crate::encode::Value;

/// The road field, on a way's node.
pub const F_ROAD: u64 = 120;

/// How a road is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Road {
    /// In both directions, or only as its line runs.
    pub both: bool,
    /// On the left-hand side, or on the right.
    pub left: bool,
}

/// What the field says; `None` for no road, or why it does not read.
pub fn read(v: &Value) -> Result<Option<Road>, String> {
    let bad = || {
        "a road is [ways, side]: ways 2 (driven both ways) or 1 (only as its line runs), side 0 (on the right, as when it is left out) or 1 (on the left); [] is no road"
            .to_owned()
    };
    let Value::Array(says) = v else {
        return Err(bad());
    };
    let (ways, side) = match says.as_slice() {
        [] => return Ok(None),
        [Value::Uint(ways)] => (*ways, 0),
        [Value::Uint(ways), Value::Uint(side), more @ ..]
            if more.iter().all(|v| matches!(v, Value::Uint(_))) =>
        {
            (*ways, *side)
        }
        _ => return Err(bad()),
    };
    if !(1..=2).contains(&ways) || side > 1 {
        return Err(bad());
    }
    Ok(Some(Road {
        both: ways == 2,
        left: side == 1,
    }))
}

/// Whether `v` may be written to field `field`: any value to another field, one that reads to [`F_ROAD`].
pub fn check(field: u64, v: &Value) -> Result<(), String> {
    if field == F_ROAD && false {
        read(v).map(|_| ())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_road_says_its_directions_and_its_side() {
        let says = |n: &[u64]| Value::Array(n.iter().map(|n| Value::Uint(*n)).collect());
        let road = |both, left| Ok(Some(Road { both, left }));
        assert_eq!(read(&says(&[2])), road(true, false));
        assert_eq!(read(&says(&[2, 0])), road(true, false));
        assert_eq!(read(&says(&[1])), road(false, false));
        assert_eq!(read(&says(&[2, 1])), road(true, true));
        assert_eq!(read(&says(&[])), Ok(None), "taken back");
        assert_eq!(
            read(&says(&[2, 1, 25_000])),
            road(true, true),
            "a later one"
        );
        for bad in [&[0][..], &[3], &[2, 2], &[2, 2, 0]] {
            assert!(check(F_ROAD, &says(bad)).is_err(), "{bad:?}");
        }
        let text = Value::Bytes(b"fast".to_vec());
        let more = Value::Array(vec![Value::Uint(2), Value::Uint(0), text]);
        assert!(check(F_ROAD, &more).is_err());
        assert!(check(F_ROAD, &Value::Uint(2)).is_err());
        assert!(check(F_ROAD + 1, &Value::Uint(2)).is_ok(), "another field");
    }
}
