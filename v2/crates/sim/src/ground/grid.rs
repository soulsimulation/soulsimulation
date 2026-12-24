//! Boxes on the plan found through square cells (#10471): the ground's tops (`super::scene::Terrain::with_tops`) and
//! the boxes near a carried load (`crate::activity::carry::Fixed`).
//!
//! A box is entered in each cell of [`CELL`] it touches, as long as those are no more than [`MOST`]. A larger one is
//! kept apart from them, in cells four times as wide, or four times that, and so on until it touches no more than
//! [`MOST`] of them. So a box costs about the same however large it is, and only a reader near it comes across it.
//! Every answer is the one the cells of [`CELL`] alone would give, in the same order.
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

/// The side of a cell, µm.
pub(crate) const CELL: i64 = 4_000_000;
/// The most cells one box is entered in, as in the interest grid (`crate::index`).
const MOST: i64 = 256;

/// The boxes that touch each cell, by their number.
type Cells = BTreeMap<(i64, i64), Vec<u32>>;

/// Boxes by number, each `[x0, z0, x1, z1]` in µm, entered in the order of their numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BoxGrid {
    /// The cells of [`CELL`], then those of each size after it ([`side`]).
    sizes: Vec<Cells>,
    /// The cells of [`CELL`] that each box entered in larger ones touches.
    large: BTreeMap<u32, [i64; 4]>,
}

/// The side of the cells of size `n`, µm.
fn side(n: usize) -> i64 {
    CELL << (2 * n)
}

/// The cells of size `n` that the box `b` touches: the least and most column and row.
fn touched(b: [i64; 4], n: usize) -> [i64; 4] {
    b.map(|v| v.div_euclid(side(n)))
}

/// How many cells `[i0, j0, i1, j1]` holds.
fn many(c: [i64; 4]) -> i64 {
    let along = |k: usize| (c[k + 2] - c[k] + 1).max(0);
    along(0).saturating_mul(along(1))
}

/// Whether two ranges of cells have one in common.
fn share(a: [i64; 4], b: [i64; 4]) -> bool {
    (0..2).all(|k| a[k] <= b[k + 2] && b[k] <= a[k + 2])
}

/// `see` of each cell of `cells` in the range `c` that holds any, by column, then row, until it breaks: cell by cell, or
/// through what is held where that is less.
fn each<'a, B>(
    cells: &'a Cells,
    c: [i64; 4],
    mut see: impl FnMut((i64, i64), &'a [u32]) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let [i0, j0, i1, j1] = c;
    let n = many(c);
    if n == 0 {
        return ControlFlow::Continue(());
    }
    if usize::try_from(n).is_ok_and(|n| n <= cells.len()) {
        for i in i0..=i1 {
            for j in j0..=j1 {
                if let Some(held) = cells.get(&(i, j)) {
                    see((i, j), held)?;
                }
            }
        }
    } else {
        for (&(i, j), held) in cells.range((i0, j0)..=(i1, j1)) {
            if (j0..=j1).contains(&j) {
                see((i, j), held)?;
            }
        }
    }
    ControlFlow::Continue(())
}

impl BoxGrid {
    /// Enters box `k`, whose number is above every one before it.
    pub(crate) fn enter(&mut self, k: u32, b: [i64; 4]) {
        let mut n = 0;
        while many(touched(b, n)) > MOST {
            n += 1;
        }
        if n > 0 {
            self.large.insert(k, touched(b, 0));
        }
        if self.sizes.len() <= n {
            self.sizes.resize_with(n + 1, Cells::new);
        }
        let [i0, j0, i1, j1] = touched(b, n);
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.sizes[n].entry((i, j)).or_default().push(k);
            }
        }
    }

    /// The boxes that may hold the point (x, z), each once, in no order of their numbers.
    pub(crate) fn over(&self, x: i64, z: i64) -> impl Iterator<Item = u32> + '_ {
        let held = self.sizes.iter().enumerate().filter_map(move |(n, cells)| {
            cells.get(&(x.div_euclid(side(n)), z.div_euclid(side(n))))
        });
        held.flatten().copied()
    }

    /// The boxes in the cells of [`CELL`] that the box `b` touches, each once, in the order of their numbers.
    pub(crate) fn near(&self, b: [i64; 4]) -> BTreeSet<usize> {
        let mut seen = BTreeSet::new();
        let asked = touched(b, 0);
        for (n, cells) in self.sizes.iter().enumerate() {
            let _ = each(cells, touched(b, n), |_, held| {
                let there = |k: &&u32| n == 0 || share(self.large[*k], asked);
                seen.extend(held.iter().filter(there).map(|k| *k as usize));
                ControlFlow::<()>::Continue(())
            });
        }
        seen
    }

    /// The first box that `meets`, going through the cells of [`CELL`] that the box `b` touches by column, then row, and
    /// through each cell's boxes in the order of their numbers.
    pub(crate) fn first(&self, b: [i64; 4], meets: impl Fn(u32) -> bool) -> Option<u32> {
        let (small, larger) = self.sizes.split_first()?;
        let asked = touched(b, 0);
        let mut first: Option<((i64, i64), u32)> = None;
        let _ = each(small, asked, |at, held| {
            first = held.iter().find(|k| meets(**k)).map(|k| (at, *k));
            match first {
                Some(_) => ControlFlow::Break(()),
                None => ControlFlow::Continue(()),
            }
        });
        for (n, cells) in (1..).zip(larger) {
            let _ = each(cells, touched(b, n), |_, held| {
                for k in held {
                    let c = self.large[k];
                    // The first of the cells asked for that it touches.
                    let at = ((c[0].max(asked[0]), c[1].max(asked[1])), *k);
                    if share(c, asked) && first.is_none_or(|f| at < f) && meets(*k) {
                        first = Some(at);
                    }
                }
                ControlFlow::<()>::Continue(())
            });
        }
        first.map(|(_, k)| k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 1_000_000;

    /// Every box in every cell of [`CELL`] it touches.
    #[derive(Default)]
    struct Plain(Cells);

    impl Plain {
        fn enter(&mut self, k: u32, b: [i64; 4]) {
            let [i0, j0, i1, j1] = touched(b, 0);
            for i in i0..=i1 {
                for j in j0..=j1 {
                    self.0.entry((i, j)).or_default().push(k);
                }
            }
        }

        /// The boxes of each cell that `b` touches, cell after cell.
        fn walk(&self, b: [i64; 4]) -> impl Iterator<Item = u32> + '_ {
            let [i0, j0, i1, j1] = touched(b, 0);
            let at = (i0..=i1).flat_map(move |i| (j0..=j1).map(move |j| (i, j)));
            at.filter_map(|at| self.0.get(&at)).flatten().copied()
        }
    }

    /// Numbers that are the same at every run.
    struct Draw(u64);

    impl Draw {
        fn below(&mut self, n: i64) -> i64 {
            let next = self.0.wrapping_mul(6_364_136_223_846_793_005);
            self.0 = next.wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as i64 % n
        }

        /// A box somewhere in 1.2 km: mostly a few metres a side, at times long, or as large as the ground.
        fn a_box(&mut self) -> [i64; 4] {
            let mut long = || [3, 3, 3, 30, 120, 1_200][self.below(6) as usize] * M;
            let (w, d) = (long(), long());
            let (w, d) = (self.below(w), self.below(d));
            let x = self.below(1_200 * M) - 600 * M;
            let z = self.below(1_200 * M) - 600 * M;
            // At times exactly from line to line.
            match self.below(4) {
                0 => [x, z, x + w, z + d].map(|v| v.div_euclid(CELL) * CELL),
                _ => [x, z, x + w, z + d],
            }
        }
    }

    #[test]
    fn i10471_large_boxes_kept_apart_give_the_same_answers_in_the_same_order() {
        let mut draw = Draw(10_471);
        let (mut large, mut firsts) = (0, 0);
        for round in 0..12 {
            let (mut grid, mut plain) = (BoxGrid::default(), Plain::default());
            let boxes: Vec<[i64; 4]> = (0..60).map(|_| draw.a_box()).collect();
            for (k, b) in (0..).zip(&boxes) {
                grid.enter(k, *b);
                plain.enter(k, *b);
            }
            large += grid.large.len();
            for _ in 0..300 {
                let b = draw.a_box();
                let near: BTreeSet<usize> = plain.walk(b).map(|k| k as usize).collect();
                assert_eq!(grid.near(b), near, "round {round}: near {b:?}");
                // Some of the boxes that meet it.
                let (of, but) = (1 + draw.below(9) as u32, draw.below(9) as u32);
                let meets = |k: u32| k % of == but % of && share(boxes[k as usize], b);
                let first = plain.walk(b).find(|k| meets(*k));
                assert_eq!(grid.first(b, meets), first, "round {round}: first {b:?}");
                firsts += usize::from(first.is_some());
                let at = [b[0], b[1], b[0], b[1]];
                let holds = |k: &u32| share(boxes[*k as usize], at);
                let mut over: Vec<u32> = grid.over(b[0], b[1]).filter(holds).collect();
                over.sort_unstable();
                let all: Vec<u32> = plain.walk(at).filter(holds).collect();
                assert_eq!(over, all, "round {round}: over {at:?}");
            }
        }
        assert!(large > 50 && firsts > 500, "{large} large, {firsts} found");
    }

    #[test]
    fn i10471_a_box_is_entered_in_few_cells_however_large_it_is() {
        let mut grid = BoxGrid::default();
        let sizes = [1, 100, 1_000, 100_000, 1_000_000, i64::MAX / M];
        for (k, s) in (0..).zip(sizes) {
            grid.enter(k, [-s * M, -s * M, s * M, s * M]);
        }
        let held = grid.sizes.iter().flat_map(BTreeMap::values);
        let entered: usize = held.map(Vec::len).sum();
        assert!(entered <= sizes.len() * 256, "{entered} entries");
        assert_eq!(grid.over(0, 0).count(), sizes.len());
        // Asked for everything, it goes through what it holds, not through every cell.
        let all = [i64::MIN, i64::MIN, i64::MAX, i64::MAX];
        assert_eq!(grid.near(all).len(), sizes.len());
        assert_eq!(grid.first(all, |k| k > 0), Some(5));
    }
}
