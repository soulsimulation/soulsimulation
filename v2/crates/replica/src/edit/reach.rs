//! How large the boxes and surfaces that an edit writes on a thing may be (#10471): each of their lengths at most 1 km
//! either way, as in a kind's own shape ([`BOUNDS_MOST_MM`]). And how many points an outline or a line has: at most
//! [`POINTS_MOST`] (#10490). What a world holds from before is read as it is.
//!
//! What is drawn along a line or round an outline on the open ground (a fence, a road, a pier) has its boxes in the
//! ground's own frame, wherever it stands itself, and its floors in its own; as a rule it stands at the ground's middle.
//! How far a box or a floor lies from there is where it is, not how long it is. So there the most is of its lengths
//! alone, and it may lie anywhere on the largest ground there can be ([`GROUND_MOST_MM`], #10541).
use crate::encode::Value;
use crate::kinds::defined::BOUNDS_MOST_MM;
use crate::select::{F_LINE, F_OUTLINE, F_SOLIDS, F_SURFACES};

/// The refusal of a larger one.
pub const TOO_LARGE: &str = "edit.shape-too-large";

/// The most the open ground may reach from side to side, mm: 16 km (#10490).
pub const GROUND_MOST_MM: i64 = 16_000_000;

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

/// The fields a thing drawn round an outline or along a line has one of.
pub const DRAWN: [u64; 2] = [F_OUTLINE, F_LINE];

/// Whether `field` holds boxes (12) or surfaces (14).
pub fn has_shape(field: u64) -> bool {
    matches!(field, F_SOLIDS | F_SURFACES)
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
/// may be written to `field`, or why not. `laid`: they are in the ground's frame, as those of a thing drawn along a line
/// or round an outline on it are. Any row may go into another field, and a row of another shape is left to its own check.
pub fn check(field: u64, rows: &Value, laid: bool) -> Result<(), String> {
    let Value::Array(rows) = rows else {
        return Ok(());
    };
    let past = |r: &Value| match (field, r) {
        (F_SOLIDS, Value::Array(r)) => {
            // Its middle, by itself: where it lies.
            (r.iter().take(7).enumerate()).any(|(i, v)| i != 4 && (i > 1 || !laid) && far(v))
        }
        (F_SURFACES, Value::Array(r)) => r.iter().any(|v| match v {
            Value::Array(ring) if laid => wide(ring),
            Value::Array(ring) => ring.iter().any(|p| match p {
                Value::Array(p) => p.iter().any(far),
                p => far(p),
            }),
            y => far(y),
        }),
        _ => false,
    };
    if let Some(k) = rows.iter().position(past) {
        return Err(format!(
            "field {field} row {k}: a length of a box or a surface is at most {BOUNDS_MOST_MM} mm either way; next: \
             make it smaller, or make several things of it"
        ));
    }
    match rows.iter().position(|r| laid && off(field, r)) {
        None => Ok(()),
        Some(k) => Err(format!(
            "field {field} row {k}: it lies more than {GROUND_MOST_MM} mm from the ground's middle; next: put it on \
             the ground"
        )),
    }
}

/// `v` as a whole number of mm; the largest there is for one past that, `None` for no number.
fn mm(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(n) => Some(i64::try_from(*n).unwrap_or(i64::MAX)),
        Value::Nint(n) => Some(i64::try_from(*n).map_or(i64::MIN, |n| -1 - n)),
        _ => None,
    }
}

/// Whether a surface's outline spans more than [`BOUNDS_MOST_MM`] either way from its middle, along x or along z.
fn wide(ring: &[Value]) -> bool {
    (0..2).any(|axis| {
        let at = ring.iter().filter_map(|p| match p {
            Value::Array(p) => p.get(axis).and_then(mm),
            _ => None,
        });
        let (least, most) = at.fold((i64::MAX, i64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        least < most && i128::from(most) - i128::from(least) > 2 * i128::from(BOUNDS_MOST_MM)
    })
}

/// Whether a box's middle or a point of a surface, in the ground's frame, lies past the largest ground.
fn off(field: u64, row: &Value) -> bool {
    let past = |v: &Value| mm(v).is_some_and(|v| !(-GROUND_MOST_MM..=GROUND_MOST_MM).contains(&v));
    match (field, row) {
        (F_SOLIDS, Value::Array(r)) => r.iter().take(2).any(past),
        (F_SURFACES, Value::Array(r)) => r.iter().any(|v| match v {
            Value::Array(ring) => ring.iter().any(|p| match p {
                Value::Array(p) => p.iter().any(past),
                p => past(p),
            }),
            _ => false,
        }),
        _ => false,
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
            assert_eq!(check(F_SOLIDS, &turned, false), Ok(()));
            let ring = Value::Array(vec![row(&[0, 0]), row(&[side, 0]), row(&[0, side])]);
            let flat = Value::Array(vec![Value::Array(vec![n(side), ring])]);
            assert_eq!(check(F_SURFACES, &flat, false), Ok(()));
        }
        for over in [most + 1, -most - 1, i64::MAX, i64::MIN] {
            for k in [0, 1, 2, 3, 5, 6] {
                let mut r = [0, 0, 5, 5, 0, 0, 9];
                r[k] = over;
                let why = check(F_SOLIDS, &list(row(&r)), false).unwrap_err();
                assert!(why.starts_with("field 12 row 1: "), "{why}");
            }
            let ring = Value::Array(vec![row(&[0, 0]), row(&[9, 0]), row(&[0, over])]);
            let wide = Value::Array(vec![Value::Array(vec![n(0), ring])]);
            assert!(check(F_SURFACES, &wide, false).is_err());
            let high = Value::Array(vec![Value::Array(vec![n(over), Value::Array(vec![])])]);
            assert!(check(F_SURFACES, &high, false).is_err());
            // Another field's rows are its own.
            assert_eq!(check(16, &list(row(&[over, 0])), false), Ok(()));
        }
        assert_eq!(check(F_SOLIDS, &n(i64::MAX), false), Ok(()));
    }

    #[test]
    fn i10541_what_is_drawn_on_the_ground_is_measured_by_its_lengths_alone() {
        let most = BOUNDS_MOST_MM;
        let ring = |r: &[[i64; 2]]| {
            let ring = r.iter().map(|p| row(p)).collect();
            Value::Array(vec![Value::Array(vec![n(40), Value::Array(ring)])])
        };
        let boxed = |r: [i64; 7]| Value::Array(vec![row(&r)]);
        // A box and a floor of the most, wherever they lie on the largest ground.
        for at in [0, 2_000_000, GROUND_MOST_MM, -GROUND_MOST_MM] {
            let b = boxed([at, -at, most, most, 0, 0, 1_200]);
            assert_eq!(check(F_SOLIDS, &b, true), Ok(()), "{at}");
            let to = if at > 0 { at - 2 * most } else { at + 2 * most };
            let f = ring(&[[at, 0], [to, 0], [to, 6_000]]);
            assert_eq!(check(F_SURFACES, &f, true), Ok(()), "{at}");
            if at != 0 {
                assert!(check(F_SOLIDS, &b, false).is_err(), "{at} from its thing");
                assert!(check(F_SURFACES, &f, false).is_err(), "{at} from its thing");
            }
        }
        // A longer one is refused as on any other thing, near the ground's middle and far from it.
        for at in [0, 2_000_000] {
            for k in [2, 3, 5, 6] {
                let mut r = [at, at, 5, 5, 0, 0, 9];
                r[k] = most + 1;
                let why = check(F_SOLIDS, &boxed(r), true).unwrap_err();
                assert!(why.starts_with("field 12 row 0: a length"), "{why}");
            }
            for f in [
                ring(&[[at, 0], [at + 2 * most + 1, 0], [at, 9]]),
                ring(&[[0, at], [9, at], [0, at - 2 * most - 1]]),
                ring(&[[i64::MIN, 0], [i64::MAX, 0], [0, 9]]),
            ] {
                let why = check(F_SURFACES, &f, true).unwrap_err();
                assert!(why.starts_with("field 14 row 0: a length"), "{why}");
            }
        }
        // And one past the largest ground, however short.
        let past = GROUND_MOST_MM + 1;
        for (field, v) in [
            (F_SOLIDS, boxed([0, -past, 5, 5, 0, 0, 9])),
            (F_SURFACES, ring(&[[past, 0], [past + 9, 0], [past, 9]])),
        ] {
            let why = check(field, &v, true).unwrap_err();
            assert!(why.contains("from the ground's middle"), "{why}");
        }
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
