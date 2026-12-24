//! How large the boxes and surfaces that an edit writes on a thing may be (#10471): each of their lengths at most 1 km
//! either way, as in a kind's own shape ([`BOUNDS_MOST_MM`]). And how many points an outline or a line has: at most
//! [`POINTS_MOST`] (#10490). What a world holds from before is read as it is.
use crate::encode::Value;
use crate::kinds::defined::BOUNDS_MOST_MM;
use crate::select::{F_LINE, F_OUTLINE, F_SOLIDS, F_SURFACES};

/// The refusal of a larger one.
pub const TOO_LARGE: &str = "edit.shape-too-large";

/// The most points an outline (a lake, a named place, a planted area) or a line (a stream, a path, a fence) may have.
pub const POINTS_MOST: usize = 4_096;

/// Whether `v` is a number farther from 0 than [`BOUNDS_MOST_MM`] mm.
fn far(v: &Value) -> bool {
    let most = BOUNDS_MOST_MM.unsigned_abs();
    match v {
        Value::Uint(n) => *n > most,
        // -1 - n
        Value::Nint(n) => *n >= most,
        _ => false,
    }
}

/// Whether `field` holds the points of an outline (11) or a line (16).
pub fn has_points(field: u64) -> bool {
    matches!(field, F_OUTLINE | F_LINE)
}

/// Whether `field`, an outline or a line that is `was` now, may become `to`, or why not: it has [`POINTS_MOST`] points at
/// most, or no more than it had, so that a longer one from before may change and get shorter. Anything may go into
/// another field.
pub fn points(field: u64, was: Option<&Value>, to: &Value) -> Result<(), String> {
    let count = |v: &Value| match v {
        Value::Array(points) => points.len(),
        _ => 0,
    };
    let has = count(to);
    if !has_points(field) || has <= was.map_or(0, count).max(POINTS_MOST) {
        return Ok(());
    }
    Err(format!(
        "field {field}: {has} points; an outline or a line has {POINTS_MOST} at most; next: leave out points that lie \
         nearly on a straight line"
    ))
}

/// Whether the boxes (field 12, `[cx, cz, hx, hz, yaw, y0, y1, ...]`) or surfaces (field 14, `[y, ring]`) in `rows`
/// may be written to `field`, or why not. Any row may go into another field, and a row of another shape is left to its
/// own check.
pub fn check(field: u64, rows: &Value) -> Result<(), String> {
    let Value::Array(rows) = rows else {
        return Ok(());
    };
    let past = |r: &Value| match (field, r) {
        (F_SOLIDS, Value::Array(r)) => {
            (r.iter().take(7).enumerate()).any(|(i, v)| i != 4 && far(v))
        }
        (F_SURFACES, Value::Array(r)) => r.iter().any(|v| match v {
            Value::Array(ring) => ring.iter().any(|p| match p {
                Value::Array(p) => p.iter().any(far),
                p => far(p),
            }),
            y => far(y),
        }),
        _ => false,
    };
    match rows.iter().position(past) {
        None => Ok(()),
        Some(k) => Err(format!(
            "field {field} row {k}: a length of a box or a surface is at most {BOUNDS_MOST_MM} mm either way; next: \
             make it smaller, or make several things of it"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: i64) -> Value {
        match u64::try_from(v) {
            Ok(v) => Value::Uint(v),
            Err(_) => Value::Nint((-1 - v) as u64),
        }
    }

    fn row(v: &[i64]) -> Value {
        Value::Array(v.iter().copied().map(n).collect())
    }

    #[test]
    fn i10471_the_lengths_of_a_box_or_a_surface_are_a_kilometre_at_most() {
        let most = BOUNDS_MOST_MM;
        let list = |r: Value| Value::Array(vec![row(&[0, 0, 5, 5, 0, 0, 9]), r]);
        for side in [most, -most] {
            // The turn is no length.
            let turned = list(row(&[side, 0, most, most, 9 * most, side, most]));
            assert_eq!(check(F_SOLIDS, &turned), Ok(()));
            let ring = Value::Array(vec![row(&[0, 0]), row(&[side, 0]), row(&[0, side])]);
            let flat = Value::Array(vec![Value::Array(vec![n(side), ring])]);
            assert_eq!(check(F_SURFACES, &flat), Ok(()));
        }
        for over in [most + 1, -most - 1, i64::MAX, i64::MIN] {
            for k in [0, 1, 2, 3, 5, 6] {
                let mut r = [0, 0, 5, 5, 0, 0, 9];
                r[k] = over;
                let why = check(F_SOLIDS, &list(row(&r))).unwrap_err();
                assert!(why.starts_with("field 12 row 1: "), "{why}");
            }
            let ring = Value::Array(vec![row(&[0, 0]), row(&[9, 0]), row(&[0, over])]);
            let wide = Value::Array(vec![Value::Array(vec![n(0), ring])]);
            assert!(check(F_SURFACES, &wide).is_err());
            let high = Value::Array(vec![Value::Array(vec![n(over), Value::Array(vec![])])]);
            assert!(check(F_SURFACES, &high).is_err());
            // Another field's rows are its own.
            assert_eq!(check(16, &list(row(&[over, 0]))), Ok(()));
        }
        assert_eq!(check(F_SOLIDS, &n(i64::MAX)), Ok(()));
    }

    #[test]
    fn i10490_an_outline_or_a_line_has_4096_points_at_most() {
        let of = |n: usize| Value::Array(vec![row(&[0, 0]); n]);
        for field in [F_OUTLINE, F_LINE] {
            assert_eq!(points(field, None, &of(POINTS_MOST)), Ok(()));
            let why = points(field, Some(&of(3)), &of(POINTS_MOST + 1)).unwrap_err();
            assert!(
                why.contains("4097 points; ") && why.contains("; next: "),
                "{why}"
            );
        }
        // One with more from before may change and get shorter, never longer.
        let old = of(POINTS_MOST + 9);
        for (n, taken) in [(8, true), (9, true), (10, false)] {
            let to = of(POINTS_MOST + n);
            assert_eq!(points(F_LINE, Some(&old), &to).is_ok(), taken, "{n} over");
        }
        let other = points(25, None, &of(POINTS_MOST + 1));
        assert_eq!(other, Ok(()), "another field's rows");
    }
}
