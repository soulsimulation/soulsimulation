//! The history filed and read again. That it is the same to the last fact is asked after every edit, undo and redo of
//! this module's tests ([`same_again`], called by their world); here is what a file does that is not whole.

use super::tests::{W, spot};
use super::*;
use replica::edit::{Op, Ref};

/// `history`, filed and read by a start.
pub(super) fn again(history: &History, zone: Id, most: usize) -> History {
    let bytes = history.snapshot().bytes(zone, 7, &BTreeMap::new(), most);
    let filed = Filed::read(&bytes).expect("it reads back");
    assert_eq!((filed.zone, filed.version), (zone, 7));
    let start = History {
        states: Arc::clone(&history.states),
        ..History::with_limit(history.limit)
    };
    start.going_on(filed)
}

/// That a start goes on with just this `history`. Not asked of one over 256 KiB, whose every fact is written out here.
pub(super) fn same_again(history: &History, zone: Id) {
    if history.kept() > 256 << 10 {
        return;
    }
    let read = again(history, zone, usize::MAX);
    assert_eq!(format!("{read:?}"), format!("{history:?}"));
}

#[test]
fn a_file_that_is_cut_or_changed_or_of_another_form_is_no_history() {
    let mut w = W::new(KEPT_MOST);
    w.furnish(None);
    let taken = BTreeMap::from([(w.root, 3)]);
    let bytes = w.history.snapshot().bytes(w.root, 9, &taken, FILED_MOST);
    assert_eq!(Filed::read(&bytes).expect("whole").taken, taken);
    for cut in [0, 31, 32, bytes.len() / 2, bytes.len() - 1] {
        assert!(Filed::read(&bytes[..cut]).is_none(), "{cut}");
    }
    let mut changed = bytes.clone();
    *changed.last_mut().expect("a byte") ^= 1;
    assert!(Filed::read(&changed).is_none());
    // The form is the array's first number, right behind its head.
    let mut body = bytes[32..].to_vec();
    body[1] = 2;
    let purpose = replica::ids::Purpose::StatePrivate;
    let mut other = replica::ids::Hash::of(purpose, &body).digest().to_vec();
    other.extend(body);
    assert!(Filed::read(&other).is_none(), "a later build's form");
}

#[test]
fn a_file_holds_the_newest_edits_that_go_in_and_none_older() {
    let mut w = W::new(KEPT_MOST);
    let (room, ..) = w.furnish(None);
    for x in 1..=20 {
        let (node, at) = (Ref::Node(room), spot(x * 1_000, None));
        w.edit(vec![Op::Move { node, at }], None);
    }
    let all = w.history.steps();
    let whole = (w.history.snapshot()).bytes(w.root, 7, &BTreeMap::new(), usize::MAX);
    let few = again(&w.history, w.root, whole.len() / 2);
    let kept = few.steps();
    assert!((1..all.len()).contains(&kept.len()), "{}", kept.len());
    assert_eq!(kept, all[all.len() - kept.len()..]);
    assert_eq!(again(&w.history, w.root, 10).depth(), (0, 0));
}
