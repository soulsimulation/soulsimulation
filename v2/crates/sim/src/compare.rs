//! Whether two things would stand in each other. A choice of place compares what goes there, at each place it may go to
//! (`crate::ground::scene::slot_spots`), with everything that lies about, each a list of boxes (or, on the plan, of
//! outlines); it takes a bounded number of comparisons for each thing that lies there:
//!
//! - A thing of more than [`BOXES_MOST`] boxes counts as the one box round them all.
//! - The one box round each thing is compared first, and its own boxes only where those two meet.
//! - Past [`PAIRS_MOST`] pairs of their own boxes in one choice, a thing counts as the one box round it.
//!
//! Each errs to one side: a thing may count as standing where there is a gap between its boxes, never as clear of a place
//! it stands in. What the library holds stays far below both numbers and is compared box by box.

use std::cell::Cell;
use std::collections::BTreeMap;

use replica::encode::Value;
use replica::kinds::solid::{self, F_SOLIDS, Solid};
use replica::pose::{Quat, Vec3};

use crate::activity::carry::Quad;

/// The most boxes of one thing that are compared one by one; the library's most is 7.
pub const BOXES_MOST: usize = 64;
/// The most pairs of boxes one choice compares: twenty places, each with twenty things of seven boxes round a thing of
/// seven, are 19,600.
pub const PAIRS_MOST: usize = 32_768;

/// The farthest a row's numbers may be from nought, mm ([`solid::now`]): 1,000 km.
const FAR_MM: i64 = 1_000_000_000;

#[cfg(test)]
thread_local! {
    /// How many boxes and places were held against another on this thread.
    pub(crate) static COMPARED: Cell<usize> = const { Cell::new(0) };
}

/// A thing's boxes and the one box round them.
#[derive(Clone, Debug)]
pub struct Boxes<T> {
    round: T,
    all: Vec<T>,
}

impl<T: Clone> Boxes<T> {
    fn new(all: Vec<T>, round: T) -> Boxes<T> {
        let all = match all.len() > BOXES_MOST {
            true => vec![round.clone()],
            false => all,
        };
        Boxes { round, all }
    }
}

impl Boxes<Solid> {
    /// The boxes `all`; none for a thing with none.
    pub fn solids(all: Vec<Solid>) -> Option<Boxes<Solid>> {
        let round = round(&all)?;
        Some(Boxes::new(all, round))
    }
}

impl Boxes<Quad> {
    /// The outlines `all`, on one plan; none for a thing with none.
    pub fn outlines(all: Vec<Quad>) -> Option<Boxes<Quad>> {
        let round = ring_round(all.iter())?;
        Some(Boxes::new(all, round))
    }
}

/// The level outline round `rings`.
fn ring_round<'a>(rings: impl Iterator<Item = &'a Quad>) -> Option<Quad> {
    let [x0, z0, x1, z1] = rings.flatten().fold(None, |b: Option<[i64; 4]>, p| {
        let [x0, z0, x1, z1] = b.unwrap_or([p[0], p[1], p[0], p[1]]);
        Some([x0.min(p[0]), z0.min(p[1]), x1.max(p[0]), z1.max(p[1])])
    })?;
    Some([[x0, z0], [x1, z0], [x1, z1], [x0, z1]])
}

/// The level box round `all`.
fn round(all: &[Solid]) -> Option<Solid> {
    Some(Solid {
        ring: ring_round(all.iter().map(|b| &b.ring))?,
        y0: all.iter().map(|b| b.y0).min()?,
        y1: all.iter().map(|b| b.y1).max()?,
    })
}

/// The rows of a thing's box field, or the one row round them when they are more than [`BOXES_MOST`], so that a thing that
/// is turned and set at many places is read once. None for more than that which can't be read. The one row reaches no
/// farther than [`FAR_MM`], as far as a row may.
pub fn few(rows: Value) -> Option<Value> {
    if !matches!(&rows, Value::Array(r) if r.len() > BOXES_MOST) {
        return Some(rows);
    }
    let fields = BTreeMap::from([(F_SOLIDS, rows)]);
    let b = round(&solid::now(&fields, Vec3::ZERO, Quat::IDENTITY).ok()?)?;
    // Whole millimetres, outward; an odd span is a millimetre more, as a row has its middle and its halves.
    let whole = |lo: i64, hi: i64| {
        let (lo, hi) = (lo.div_euclid(1000), -(-hi).div_euclid(1000));
        (lo.clamp(-FAR_MM, FAR_MM), hi.clamp(-FAR_MM, FAR_MM))
    };
    let span = |lo: i64, hi: i64| {
        let (lo, hi) = whole(lo, hi);
        let half = (hi - lo + 1) / 2;
        (lo + half, half)
    };
    let ([x0, z0], [x1, z1]) = (b.ring[0], b.ring[2]);
    let ((cx, hx), (cz, hz)) = (span(x0, x1), span(z0, z1));
    let (y0, y1) = whole(b.y0, b.y1);
    let row = [cx, cz, hx, hz, 0, y0, y1].map(replica::sky::int);
    Some(Value::Array(vec![Value::Array(row.to_vec())]))
}

/// What one choice may still compare, of its [`PAIRS_MOST`].
#[derive(Debug)]
pub struct Pairs(Cell<usize>);

impl Default for Pairs {
    fn default() -> Pairs {
        Pairs(Cell::new(PAIRS_MOST))
    }
}

impl Pairs {
    /// Whether `a` and `b` meet, as `meet` says of two boxes: the ones round them, then their own.
    pub fn meet<T>(&self, a: &Boxes<T>, b: &Boxes<T>, meet: impl Fn(&T, &T) -> bool) -> bool {
        let one = |a: &T, b: &T| {
            #[cfg(test)]
            COMPARED.set(COMPARED.get() + 1);
            meet(a, b)
        };
        if !one(&a.round, &b.round) {
            return false;
        }
        let Some(left) = self.0.get().checked_sub(a.all.len() * b.all.len()) else {
            return true;
        };
        self.0.set(left);
        a.all.iter().any(|a| b.all.iter().any(|b| one(a, b)))
    }
}
