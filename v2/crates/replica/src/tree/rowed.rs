//! A change of a node that holds a large field, made once for every copy of a tree (#10197).
//!
//! The open ground's tiles are the one field as large as the world: 86 MB at 4 km a side. A world has some eight copies
//! of its tree: the checker's, the live world's, the walkers' town and its planner's, those that are published, streamed
//! and stored. They share a node's fields until one changes them. Were each to make the change by itself, each would hold
//! a ground of its own from then on and copy it whole at every later change, two of them on the clock (#10541). What comes
//! of a change follows from the fields and the change alone, so what one tree made the others take: the check runs off the
//! clock and first, so the clock finds it made.
//!
//! No reader can tell a shared field from one made again: the fields a tree takes are those it would have made. Where it
//! asks with the very fields that they were made of, that is so by itself. Where its fields only read the same (a tree
//! read from a checkpoint, or one that fell behind), they are compared with what it would have made, and it shares them
//! again from there on.

use super::R;
use super::blocks::{Cut, Of, touched};
use crate::encode::{Value, encoded_len};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

type Fields = BTreeMap<u64, Value>;

/// A change of one field: rows put into it, and the length they leave it with ([`crate::effects::Change::Rows`]), or the
/// field set.
enum By<R, V> {
    Rows(R, Option<u64>),
    Set(V),
}

/// A change made: `field` of the fields `of` changed `by` this gave the fields `to`.
struct Made {
    /// Held weakly, so the ground as it was is let go of with its last tree. While this stands no other fields can have
    /// its address, and fields it names are never written in place, only copied or moved.
    of: Weak<Fields>,
    field: u64,
    /// A value set is the one in `to`.
    by: By<Vec<Value>, ()>,
    to: Arc<Fields>,
    /// Of a field kept in blocks, those that the rows changed, packed and hashed.
    cut: Option<Cut>,
}

/// The changes kept: an edit makes one or two of the ground, and a tree may take them some edits later.
const KEPT: usize = 4;
/// Fields of fewer bytes are copied in well under a millisecond: each tree makes its own.
const LARGE: usize = 1 << 20;
/// Rows of more bytes than one edit may write are put in by each tree itself.
const ROWS_MOST: usize = crate::edit::WRITTEN_MOST;

static LAST: Mutex<VecDeque<Arc<Made>>> = Mutex::new(VecDeque::new());

fn last() -> std::sync::MutexGuard<'static, VecDeque<Arc<Made>>> {
    LAST.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lets go of the changes of fields that no tree holds any more: nobody can ask for them. What such a change gave may be
/// all that still held the fields of the next one, so one at a time, each let go of with the lock free.
pub(super) fn forget() {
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

impl Made {
    /// Whether this is what `by` makes of `field` of `fields`.
    fn is(&self, fields: &Arc<Fields>, field: u64, by: &By<&[Value], &Value>) -> bool {
        let (same, by_rows) = match (&self.by, by) {
            _ if self.field != field => return false,
            (By::Rows(a, m), By::Rows(b, n)) => (m == n && a == b, Some((*b, *n))),
            (By::Set(()), By::Set(v)) => (self.to.get(&field) == Some(*v), None),
            _ => return false,
        };
        if !same || std::ptr::eq(self.of.as_ptr(), Arc::as_ptr(fields)) {
            return same;
        }
        let others = |f: &Fields| f.len() - usize::from(f.contains_key(&field));
        others(fields) == others(&self.to)
            && (fields.iter()).all(|(n, v)| *n == field || self.to.get(n) == Some(v))
            && by_rows.is_none_or(|(rows, len)| {
                let (now, to) = (fields.get(&field), self.to.get(&field));
                to.is_some_and(|to| crate::edit::rows_give(now, rows, len, to))
            })
    }
}

/// What `by` makes of `field` of `fields`, where a tree made it before.
fn made(fields: &Arc<Fields>, field: u64, by: &By<&[Value], &Value>) -> Option<Arc<Made>> {
    // Compared with the lock free: the clock may ask meanwhile.
    let kept: Vec<Arc<Made>> = last().iter().rev().cloned().collect();
    crate::laps::lap("rowed: before");
    let found = kept.iter().find(|m| m.is(fields, field, by)).cloned();
    let how = match &found {
        Some(m) if std::ptr::eq(m.of.as_ptr(), Arc::as_ptr(fields)) => "SAME",
        Some(_) => "READS",
        None => "MISS",
    };
    eprintln!(
        "ROWED {how} on {:?} of {:p} x{} field {field} kept {}",
        std::thread::current().name().unwrap_or("?"),
        Arc::as_ptr(fields),
        Arc::strong_count(fields),
        kept.len()
    );
    crate::laps::lap("rowed: looked");
    found
}

/// Keeps a change made for the other trees.
fn keep(made: Made) -> Arc<Made> {
    forget();
    let made = Arc::new(made);
    let mut kept = last();
    let oldest = (kept.len() == KEPT).then(|| kept.pop_front());
    kept.push_back(Arc::clone(&made));
    drop(kept);
    drop(oldest);
    made
}

/// What a change of a large field gave.
pub(super) struct Changed(Arc<Made>);

impl Changed {
    /// All the node's fields after it.
    pub(super) fn fields(&self) -> Arc<Fields> {
        Arc::clone(&self.0.to)
    }

    /// The field's blocks that changed, where it is kept in blocks and its maker shared it.
    pub(super) fn cut(&self) -> Option<&Cut> {
        self.0.cut.as_ref()
    }
}

/// `fields` with `rows` put into `field` ([`crate::effects::rows_into`], its refusals too), shared with every tree that
/// makes the same change of the same fields; none where the field is small or the rows are many. In a world that keeps
/// such a field in blocks, `of` says whose they are.
pub(super) fn fields_with(
    fields: &Arc<Fields>,
    field: u64,
    rows: &[Value],
    len: Option<u64>,
    of: Option<Of>,
) -> R<Option<Changed>> {
    let Some(now) = fields.get(&field) else {
        return Ok(None);
    };
    if encoded_len(now) < LARGE || rows.iter().map(encoded_len).sum::<usize>() > ROWS_MOST {
        return Ok(None);
    }
    if let Some(made) = made(fields, field, &By::Rows(rows, len)) {
        return Ok(Some(Changed(made)));
    }
    let to = crate::effects::rows_into(Some(now), rows, len)?;
    crate::laps::lap("rowed: MADE");
    // A tree alone (a log read again) may change many times before it is sealed.
    let of = of.filter(|_| Arc::strong_count(fields) > 1);
    let cut = of.and_then(|of| Cut::new(of, &to, &touched(rows)?));
    crate::laps::lap(if cut.is_some() { "rowed: CUT" } else { "rowed: no cut" });
    Ok(Some(Changed(keep(Made {
        of: Arc::downgrade(fields),
        field,
        by: By::Rows(rows.to_vec(), len),
        to: Arc::new(but(fields, field, to)),
        cut,
    }))))
}

/// Whether these are the only `fields` there are, and may be written in place.
pub(super) fn alone(fields: &Arc<Fields>) -> bool {
    if Arc::strong_count(fields) > 1 && large(fields) {
        // What is kept of a change that no tree can ask for any more is nobody's.
        forget();
    }
    Arc::strong_count(fields) == 1
}

/// `fields` with `to` in `field`: shared with every tree that makes the same change of the same fields where they hold a
/// large field, that one or another, which is not copied again then.
pub(super) fn fields_but(fields: &Arc<Fields>, field: u64, to: Value) -> Arc<Fields> {
    if !large(fields) {
        return Arc::new(but(fields, field, to));
    }
    let made = made(fields, field, &By::Set(&to)).unwrap_or_else(|| {
        keep(Made {
            of: Arc::downgrade(fields),
            field,
            by: By::Set(()),
            to: Arc::new(but(fields, field, to)),
            cut: None,
        })
    });
    Arc::clone(&made.to)
}

fn large(fields: &Fields) -> bool {
    fields.values().any(|v| encoded_len(v) >= LARGE)
}

/// A copy of `fields` with `to` in `field`: the value it replaces is not copied first.
fn but(fields: &Fields, field: u64, to: Value) -> Fields {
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

    fn with(of: &Arc<Fields>, field: u64, rows: &[Value], len: Option<u64>) -> Arc<Fields> {
        let made = fields_with(of, field, rows, len, None).unwrap();
        made.expect("a large field").fields()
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
        let made = |rows: &[Value]| with(&was, 25, rows, None);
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
        let both = with(&next, 25, &ninth, None);
        assert_eq!(both.get(&24), Some(&Value::Uint(64_000)));
        let Some(Value::Array(rows)) = both.get(&25) else {
            panic!("a field of rows")
        };
        assert_eq!((&rows[7], &rows[9]), (&seventh[0], &ninth[0]));
    }

    /// What `change` gives is one and the same twice, once at least of many tries: another test of this process may push
    /// the change out between two.
    fn shared(change: impl Fn() -> (Arc<Fields>, Arc<Fields>)) -> bool {
        (0..100).any(|_| {
            let (a, b) = change();
            Arc::ptr_eq(&a, &b)
        })
    }

    #[test]
    fn fields_that_read_the_same_share_a_change_again_and_others_do_not() {
        let was = fields(300);
        let again = Arc::new((*was).clone());
        let rows = [row(7, 2, 4096), row(301, 5, 4096)];
        let made = |of: &Arc<Fields>| with(of, 25, &rows, Some(301));
        assert!(shared(|| (made(&was), made(&again))), "rows put in");
        let set = |of: &Arc<Fields>| fields_but(of, 24, Value::Uint(1));
        assert!(shared(|| (set(&was), set(&again))), "a small field set");
        // One that differs in a row, in another field or in how many fields it has is given its own.
        for (n, to) in [
            (25, with(&was, 25, &[row(8, 9, 4096)], None)[&25].clone()),
            (26, Value::Uint(3)),
        ] {
            let mut other = (*was).clone();
            other.insert(n, to);
            let other = Arc::new(other);
            for _ in 0..20 {
                (made(&was), set(&was));
                let mut alone = (*other).clone();
                let now = crate::effects::rows_into(other.get(&25), &rows, Some(301));
                alone.insert(25, now.unwrap());
                assert!(*made(&other) == alone, "rows put in, field {n} another");
                let mut alone = (*other).clone();
                alone.insert(24, Value::Uint(1));
                assert!(*set(&other) == alone, "a field set, field {n} another");
            }
        }
    }

    /// #10541: a tree that sets a small field beside the ground goes on sharing the ground, and one alone writes in place.
    #[test]
    fn a_field_set_beside_a_large_one_is_shared_and_alone_it_is_written_in_place() {
        let was = fields(300);
        let both = |of: &Arc<Fields>| {
            let next = fields_but(of, 24, Value::Uint(7));
            with(&next, 25, &[row(9, 4, 4096)], None)
        };
        assert!(shared(|| (both(&was), both(&was))), "one, then the other");
        let two = both(&was);
        assert_eq!(two.get(&24), Some(&Value::Uint(7)));
        let small = Arc::new(Fields::from([(24, Value::Uint(1))]));
        let of = |to| fields_but(&small, 24, Value::Uint(to));
        assert!(!Arc::ptr_eq(&of(2), &of(2)), "small fields are each tree's own");
        // What is kept of a change that nobody can ask for again leaves its last holder alone.
        let mut tree = fields(300);
        tree = fields_but(&tree, 24, Value::Uint(2));
        assert!((0..2000).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(1));
            alone(&tree)
        }));
        let held = Arc::clone(&tree);
        assert!(!alone(&tree));
        drop(held);
    }

    #[test]
    fn a_small_field_and_many_rows_are_each_trees_own_and_a_refusal_is_told() {
        let (small, large) = (fields(10), fields(300));
        let own =
            |f: &Arc<Fields>, rows: &[Value]| fields_with(f, 25, rows, None, None).unwrap().is_none();
        assert!(own(&small, &[row(7, 2, 10)]));
        let many = |bytes| (0..300).map(|at| row(at, 2, bytes)).collect::<Vec<_>>();
        assert!(own(&large, &many(ROWS_MOST / 300)));
        assert!(!own(&large, &many(4096)), "a wide edit is shared too");
        assert!(!own(&large, &[row(7, 2, 10)]));
        let refused = fields_with(&large, 25, &[row(900, 2, 10)], None, None).err();
        assert_eq!(refused.expect("refused").name, crate::edit::ROWS_SHAPE);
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
            let made = with(&was, field, &rows, len);
            assert!(*made == alone, "field {field}, length {len:?}");
        }
    }

    #[test]
    fn what_no_tree_holds_is_let_go_of() {
        let mut tree = fields(300);
        let mut seen = Vec::new();
        for k in 0..3 {
            tree = with(&tree, 25, &[row(k, 2, 4096)], None);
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
