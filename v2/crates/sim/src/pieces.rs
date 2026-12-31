//! A long build off the clock, done in pieces: a whole ground is cut square by square and read building by building, and
//! before each piece the thread that does it may rest (#10130). A world's start and an edit never rest; the look a
//! running world takes at its own ground does, so that it never fills a core (`worldd::town_compare`).
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What a thread does before each piece. It keeps its own time: this crate reads no clock.
pub type Rest = fn();

thread_local! {
    static REST: Cell<Option<Rest>> = const { Cell::new(None) };
    static THREADS: Cell<usize> = const { Cell::new(1) };
}

/// `f`, with what an edit cuts and reads again on this thread, a group of squares or a building at a time, done on at
/// most `threads` threads: only a world's start asks it, as a running world leaves its other cores alone
/// ([`crate::ground::START_THREADS`]).
pub fn spread<T>(threads: usize, f: impl FnOnce() -> T) -> T {
    let before = THREADS.replace(threads);
    let out = f();
    THREADS.set(before);
    out
}

/// `f` of each of `all`, in their order, on as many threads as [`spread`] gives this one, each taking the next that is
/// left.
pub(crate) fn each<A: Sync, T: Send>(all: &[A], f: impl Fn(&A) -> T + Sync) -> Vec<T> {
    let threads = crate::ground::fan_out(THREADS.get(), all.len());
    if threads < 2 {
        return all.iter().map(f).collect();
    }
    let (next, f, rest) = (AtomicUsize::new(0), &f, rest());
    let some = || {
        take(rest);
        let left = std::iter::from_fn(|| {
            let k = next.fetch_add(1, Ordering::Relaxed);
            all.get(k).map(|a| (k, f(a)))
        });
        left.collect::<Vec<_>>()
    };
    let mut done: Vec<(usize, T)> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..threads)
            .map(|_| crate::threads::part(s, some))
            .collect();
        let done = parts.into_iter().flat_map(crate::threads::Part::join);
        done.collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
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

    #[test]
    fn what_is_spread_comes_back_whole_and_in_its_order() {
        let all: Vec<u64> = (0..1_000).collect();
        let on = || std::thread::current().id();
        let ask = || each(&all, |n| (n * n, on()));
        let (alone, spread) = (ask(), spread(4, ask));
        assert!(
            alone.iter().all(|a| a.1 == on()),
            "an edit's are its own thread's"
        );
        assert!(spread.iter().all(|a| a.1 != on()));
        let of = |v: &[(u64, _)]| v.iter().map(|a| a.0).collect::<Vec<_>>();
        assert_eq!(of(&alone), of(&spread));
        assert_eq!(THREADS.get(), 1, "only while it is asked");
    }
    use replica::kinds::sizes::Size;
    use std::sync::atomic::AtomicU64;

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
