//! A long build off the clock, done in pieces: a whole ground is cut square by square and read building by building, and
//! before each piece the thread that does it may rest (#10130). A world's start and an edit never rest; the look a
//! running world takes at its own ground does, so that it never fills a core (`worldd::town_compare`).
use std::cell::Cell;

/// What a thread does before each piece. It keeps its own time: this crate reads no clock.
pub type Rest = fn();

thread_local! {
    static REST: Cell<Option<Rest>> = const { Cell::new(None) };
}

/// `f`, with `rest` called before each piece it does, on this thread and on those it starts for its pieces.
pub fn resting<T>(rest: Rest, f: impl FnOnce() -> T) -> T {
    let before = REST.replace(Some(rest));
    let out = f();
    REST.set(before);
    out
}

/// Before a piece.
pub(crate) fn next() {
    if let Some(rest) = REST.get() {
        rest();
    }
}

/// What this thread does before each piece, for one it starts to do some of them.
pub(crate) fn rest() -> Option<Rest> {
    REST.get()
}

/// On a thread just started: `rest`, as the one that started it has it.
pub(crate) fn take(rest: Option<Rest>) {
    REST.set(rest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::kinds::sizes::Size;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn a_whole_ground_rests_before_each_piece_only_where_it_was_asked_to() {
        static RESTS: AtomicU64 = AtomicU64::new(0);
        let count: Rest = || {
            RESTS.fetch_add(1, Ordering::Relaxed);
        };
        let w = testworld::generate(1, 0).expect("the test world");
        let im = import_eden::load(&w.text).expect("it loads");
        let ground = im.nodes["ground"];
        let cut = || {
            let open = crate::ground::OpenGround::of(&im.tree, ground, Size::Standard.radius_mm())
                .expect("the ground");
            open.cut_all(1).len() as u64
        };
        let squares = resting(count, cut);
        assert_eq!(RESTS.load(Ordering::Relaxed), squares);
        assert_eq!(cut(), squares);
        assert_eq!(RESTS.load(Ordering::Relaxed), squares, "not asked to");
    }
}
