use super::*;
use crate::ids::Scope;

/// A move in place passes only where `validate`'s frame walk would: no cycle, and no node under the moved one
/// deeper than the limit.
#[test]
fn a_move_in_place_is_refused_where_the_whole_check_would_refuse_it() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let mut f = Frames::default();
    // A chain from the root 0: 0 <- 1 <- 2 <- ... <- 20, and 100 beside it under 0.
    f.reparent(id(0), None);
    for n in 1..=20 {
        f.reparent(id(n), Some(id(n - 1)));
    }
    f.reparent(id(100), Some(id(0)));
    let moved = |n, to| BTreeMap::from([(id(n), Some(id(to)))]);
    assert!(
        f.allow(&moved(100, 20)),
        "under the chain's end, within the limit"
    );
    assert!(f.allow(&moved(5, 100)), "a subtree moved beside");
    assert!(!f.allow(&moved(5, 12)), "under its own subtree: a cycle");
    assert!(!f.allow(&moved(5, 5)), "under itself");
    // Twenty more under 100 and the chain moved under them: 1 + 20 + 20 frames is past the limit of 32.
    for n in 101..=120 {
        f.reparent(id(n), Some(id(n - 1)));
    }
    assert!(
        !f.allow(&moved(1, 120)),
        "too deep for the nodes under the moved one"
    );
    assert!(f.allow(&moved(15, 120)), "a short tail fits");
}
