//! How worn and how overgrown a thing looks (#11553): one optional field of the thing's own node, which the page draws
//! on it. It is an ordinary field written by a creator's edit (`replica::edit`, so only the world's creator writes it),
//! logged and streamed as any set is. It is how a thing looks and nothing else: what grows on it stands in nobody's
//! way, and nothing here goes on by itself.
//!
//! The field holds `[worn, overgrown]`, each a whole number from 0 to [`MOST`], per cent. The empty list is a thing
//! as its kind is drawn, as a thing without the field is and as an undo of the field leaves it
//! (`edit::claims::neutral`). Anything else is refused `edit.weathered-malformed`.

use crate::encode::Value;

/// The field, on a thing's node.
pub const F_WEATHERED: u64 = 175;
/// As worn, or as overgrown, as a thing can look.
pub const MOST: u64 = 100;

/// What the field says, `(worn, overgrown)`; none for the empty list, or why it does not read.
pub fn read(v: &Value) -> Result<Option<(u8, u8)>, String> {
    let Value::Array(says) = v else {
        return Err(MEANT.to_owned());
    };
    match says.as_slice() {
        [] => Ok(None),
        [Value::Uint(worn), Value::Uint(grown)] if *worn <= MOST && *grown <= MOST => {
            Ok(Some((*worn as u8, *grown as u8)))
        }
        _ => Err(MEANT.to_owned()),
    }
}

/// What a list that does not read is answered.
pub const MEANT: &str =
    "how worn and how overgrown a thing is are two whole numbers, [worn, overgrown], each 0 to 100; [] is neither";

/// Whether `v` may be written to field `field`: any value to another field, one that reads to [`F_WEATHERED`].
pub fn check(field: u64, v: &Value) -> Result<(), String> {
    if field == F_WEATHERED {
        read(v).map(|_| ())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_two_whole_numbers_to_a_hundred_or_none() {
        let list = |v: &[u64]| Value::Array(v.iter().map(|n| Value::Uint(*n)).collect());
        assert_eq!(read(&list(&[40, 0])), Ok(Some((40, 0))));
        assert_eq!(read(&list(&[100, 100])), Ok(Some((100, 100))));
        assert_eq!(read(&list(&[])), Ok(None));
        for bad in [
            Value::Uint(40),
            list(&[40]),
            list(&[101, 0]),
            list(&[0, 101]),
            list(&[1, 2, 3]),
            Value::Array(vec![Value::Nint(0), Value::Uint(0)]),
        ] {
            assert!(check(F_WEATHERED, &bad).is_err(), "{bad:?}");
            assert!(check(F_WEATHERED + 1, &bad).is_ok(), "another field");
        }
    }
}
