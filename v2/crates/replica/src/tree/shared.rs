//! What a tree and its frozen copies hold together until one of them writes it (#8109).
//!
//! The clock copies the tree up to a few times a tick to look at what an act would make of the world, and mostly reads
//! the copy or writes a handful of nodes in it. So a copy takes the tables as they are, by count, and only what a side
//! writes while the other still holds it is copied then, for that side alone: a table whole ([`Shared`]), the nodes a
//! page at a time ([`Paged`]). No reader can tell: each tree reads what it would have read of a copy of its own.

use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::sync::Arc;

/// A table copied when written while another tree holds it too.
#[derive(Clone, Default)]
pub(super) struct Shared<T>(Arc<T>);

impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

/// Entries a page.
const PAGE: usize = 32;

/// A growable array in pages, each copied when an entry in it is written while another tree holds the page too.
#[derive(Clone)]
pub(super) struct Paged<T> {
    /// Each [`PAGE`] entries long; those from `len` on are blanks, and nobody reads them.
    pages: Vec<Arc<[T]>>,
    len: usize,
}

impl<T: Clone> Paged<T> {
    pub(super) fn new() -> Self {
        Paged {
            pages: Vec::new(),
            len: 0,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn get(&self, i: usize) -> Option<&T> {
        (i < self.len).then(|| &self[i])
    }

    /// `blank` fills a new page's other entries.
    pub(super) fn push(&mut self, entry: T, blank: impl FnOnce() -> T) {
        if self.len.is_multiple_of(PAGE) {
            self.pages.push(vec![blank(); PAGE].into());
        }
        self.len += 1;
        let last = self.len - 1;
        self[last] = entry;
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &T> {
        self.pages.iter().flat_map(|p| p.iter()).take(self.len)
    }
}

impl<T> Index<usize> for Paged<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        debug_assert!(i < self.len);
        &self.pages[i / PAGE][i % PAGE]
    }
}

impl<T: Clone> IndexMut<usize> for Paged<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        debug_assert!(i < self.len);
        &mut Arc::make_mut(&mut self.pages[i / PAGE])[i % PAGE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_copies_its_page_alone_and_the_other_side_keeps_what_it_had() {
        let mut one = Paged::new();
        for i in 0..100 {
            one.push(i, || -1);
        }
        assert_eq!((one.len(), one.iter().count()), (100, 100));
        assert_eq!((one.get(99), one.get(100)), (Some(&99), None));
        let mut two = one.clone();
        two[40] = 7;
        two.push(100, || -1);
        assert_eq!((one[40], two[40]), (40, 7));
        assert_eq!((one.get(100), two.get(100)), (None, Some(&100)));
        let shared = (one.pages.iter().zip(&two.pages)).map(|(a, b)| Arc::ptr_eq(a, b));
        assert_eq!(shared.collect::<Vec<_>>(), [true, false, true, false]);

        let mut a = Shared::<Vec<i32>>::default();
        a.push(1);
        let mut b = a.clone();
        assert!(Arc::ptr_eq(&a.0, &b.0));
        b.push(2);
        assert_eq!((a.len(), b.len()), (1, 2));
    }
}
