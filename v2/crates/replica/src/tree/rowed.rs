//! A change of a few rows of a large field, made once for every copy of a tree (#10197).
//!
//! The open ground's tiles are the one field as large as the world: 86 MB at 4 km a side. A land edit puts a few rows
//! into it on every tree of a world: the checker's copy, the live world, the walkers' town and its planner's. Each made
//! the field anew, a whole copy, and the live world's and the town's are made on the clock. What comes of it follows from
//! the fields and the rows alone, so what one tree made the others take and share, as they shared the fields before
//! ([`super::Tree::frozen`]); the check runs off the clock and first, so the clock finds it made.
//!
//! No reader can tell a shared field from one made again: the same rows put into the same fields give equal fields.

use super::R;
use crate::encode::{Value, encoded_len};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

type Fields = BTreeMap<u64, Value>;

/// A change made: `rows` (and `len`) put into `field` of the fields `of` gave the fields `to`.
struct Made {
    /// Held weakly, so the ground as it was is let go of with its last tree. While this stands no other fields can have
    /// its address, and fields it names are never written in place, only copied.
    of: Weak<Fields>,
    field: u64,
    rows: Vec<Value>,
    len: Option<u64>,
    to: Arc<Fields>,
}

/// The changes kept: the last edit's, and the one before it, for a tree that takes it later.
const KEPT: usize = 2;
/// A field of fewer bytes is copied in well under a millisecond: each tree makes its own.
const LARGE: usize = 1 << 20;
/// Rows of more bytes than one edit may write are put in by each tree itself. A lower bound would end the sharing for
/// good at the first wide edit: each tree would then have fields of its own, and no later change finds the same ones.
const ROWS_MOST: usize = crate::edit::WRITTEN_MOST;

static LAST: Mutex<VecDeque<Made>> = Mutex::new(VecDeque::new());

fn last() -> std::sync::MutexGuard<'static, VecDeque<Made>> {
    LAST.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lets go of the changes of fields that no tree holds any more: nobody can ask for them. What such a change gave may be
/// all that still held the fields of the next one, so one at a time, each let go of with the lock free.
fn forget() {
    loop {
        let mut kept = last();
        let dead = kept.iter().position(|m| m.of.strong_count() == 0);
        let gone = dead.and_then(|i| kept.remove(i));
        drop(kept);
        if gone.is_none() {
            return;
        }
    }
}

/// `fields` with `rows` put into `field` ([`crate::effects::rows_into`], its refusals too), shared with every tree that
/// makes the same change of the same fields; none where the field is small or the rows are many, and each makes its own.
pub(super) fn fields_with(
    fields: &Arc<Fields>,
    field: u64,
    rows: &[Value],
    len: Option<u64>,
) -> R<Option<Arc<Fields>>> {
    let Some(now) = fields.get(&field) else {
        return Ok(None);
    };
    if encoded_len(now) < LARGE || rows.iter().map(encoded_len).sum::<usize>() > ROWS_MOST {
        return Ok(None);
    }
    let same = |m: &&Made| {
        std::ptr::eq(m.of.as_ptr(), Arc::as_ptr(fields))
            && m.field == field
            && m.len == len
            && m.rows == rows
    };
    let say = |what: &str| {
        let bytes: usize = rows.iter().map(encoded_len).sum();
        let near = |m: &Made| {
            format!(
                "(of {:p} {} rows {} len {:?})",
                m.of.as_ptr(),
                m.of.strong_count(),
                if m.rows == rows { "same" } else { "other" },
                m.len
            )
        };
        let kept: Vec<String> = last().iter().map(near).collect();
        eprintln!(
            "ROWED {what} on {:?} of {:p} x{} field {field} rows {} bytes {bytes} len {len:?} kept {}",
            std::thread::current().name().unwrap_or("?"),
            Arc::as_ptr(fields),
            Arc::strong_count(fields),
            rows.len(),
            kept.join(" ")
        );
    };
    let hit = last().iter().any(|m| same(&m));
    say(if hit { "HIT" } else { "MISS" });
    if let Some(m) = last().iter().find(same) {
        return Ok(Some(Arc::clone(&m.to)));
    }
    crate::laps::lap("rowed: looked");
    let to = Arc::new(but(
        fields,
        field,
        crate::effects::rows_into(Some(now), rows, len)?,
    ));
    crate::laps::lap("rowed: MADE");
    forget();
    crate::laps::lap("rowed: forgot");
    let mut kept = last();
    let oldest = (kept.len() == KEPT).then(|| kept.pop_front());
    kept.push_back(Made {
        of: Arc::downgrade(fields),
        field,
        rows: rows.to_vec(),
        len,
        to: Arc::clone(&to),
    });
    drop(kept);
    drop(oldest);
    crate::laps::lap("rowed: kept");
    Ok(Some(to))
}

/// A copy of `fields` with `to` in `field`: the value it replaces is not copied first.
pub(super) fn but(fields: &Fields, field: u64, to: Value) -> Fields {
    let mut out: Fields = fields
        .iter()
        .filter(|(n, _)| **n != field)
        .map(|(n, v)| (*n, v.clone()))
        .collect();
    out.insert(field, to);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(at: u64, byte: u8, bytes: usize) -> Value {
        Value::Array(vec![
            Value::Uint(at),
            Value::Uint(0),
            Value::Bytes(vec![byte; bytes]),
        ])
    }

    fn fields(rows: u64) -> Arc<Fields> {
        let field = Value::Array((0..rows).map(|at| row(at, 1, 4096)).collect());
        Arc::new(Fields::from([(24, Value::Uint(64_000)), (25, field)]))
    }

    #[test]
    fn a_change_of_a_large_field_is_made_once_and_is_what_each_would_make() {
        let was = fields(300);
        let alone = |rows: &[Value]| {
            let to = crate::effects::rows_into(was.get(&25), rows, None).unwrap();
            let mut all = (*was).clone();
            all.insert(25, to);
            all
        };
        let made = |rows: &[Value]| fields_with(&was, 25, rows, None).unwrap().unwrap();
        let (seventh, ninth) = ([row(7, 2, 4096)], [row(9, 3, 100)]);
        // Another test of this process may push the change out between two tries, never all of them.
        assert!((0..100).any(|_| Arc::ptr_eq(&made(&seventh), &made(&seventh))));
        assert_eq!(*made(&seventh), alone(&seventh));
        assert_eq!(
            *made(&ninth),
            alone(&ninth),
            "other rows are another change"
        );
        // The same rows into fields that were changed since are put into those.
        let next = made(&seventh);
        let both = fields_with(&next, 25, &ninth, None).unwrap().unwrap();
        assert_eq!(both.get(&24), Some(&Value::Uint(64_000)));
        let Some(Value::Array(rows)) = both.get(&25) else {
            panic!("a field of rows")
        };
        assert_eq!((&rows[7], &rows[9]), (&seventh[0], &ninth[0]));
    }

    #[test]
    fn a_small_field_and_many_rows_are_each_trees_own_and_a_refusal_is_told() {
        let (small, large) = (fields(10), fields(300));
        let own =
            |f: &Arc<Fields>, rows: &[Value]| fields_with(f, 25, rows, None).unwrap().is_none();
        assert!(own(&small, &[row(7, 2, 10)]));
        let many = |bytes| (0..300).map(|at| row(at, 2, bytes)).collect::<Vec<_>>();
        assert!(own(&large, &many(ROWS_MOST / 300)));
        assert!(!own(&large, &many(4096)), "a wide edit is shared too");
        assert!(!own(&large, &[row(7, 2, 10)]));
        let refused = fields_with(&large, 25, &[row(900, 2, 10)], None).expect_err("no such row");
        assert_eq!(refused.name, crate::edit::ROWS_SHAPE);
    }

    #[test]
    fn another_field_or_another_length_is_another_change() {
        let rows_of = |byte| Value::Array((0..300).map(|at| row(at, byte, 4096)).collect());
        let was = Arc::new(Fields::from([(25, rows_of(1)), (26, rows_of(2))]));
        let rows = [row(7, 3, 4096)];
        for (field, len) in [(25, None), (25, Some(290)), (26, Some(290)), (26, None)] {
            let mut alone = (*was).clone();
            let to = crate::effects::rows_into(was.get(&field), &rows, len);
            alone.insert(field, to.unwrap());
            let made = fields_with(&was, field, &rows, len).unwrap().unwrap();
            assert!(*made == alone, "field {field}, length {len:?}");
        }
    }

    #[test]
    fn what_no_tree_holds_is_let_go_of() {
        let mut tree = fields(300);
        let mut seen = Vec::new();
        for k in 0..3 {
            let next = fields_with(&tree, 25, &[row(k, 2, 4096)], None);
            tree = next.unwrap().unwrap();
            seen.push(Arc::downgrade(&tree));
        }
        // Another test of this process may be letting go of it at this moment.
        let gone = |w: &Weak<Fields>| {
            (0..2000).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(1));
                w.strong_count() == 0
            })
        };
        assert!(gone(&seen[0]) && gone(&seen[1]), "the grounds before");
        assert_eq!(tree.get(&24), Some(&Value::Uint(64_000)));
    }
}
