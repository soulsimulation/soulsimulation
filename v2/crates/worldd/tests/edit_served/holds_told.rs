//! #9552: a member of a crew that holds nothing of its part is told so by the world in its own view
//! (`souls:hold-out-of-reach`), and nobody else is. The other word on a hold, `souls:hold-kept`, is read back the same
//! way in [`the_other_goes_too`] and, with a body the holder may not see, in `gone_holders`.
use super::*;
use crate::heard::{Heard, in_log, in_public};

const WORD: &str = "souls:hold-out-of-reach";

/// Soul 2, sent to `to` with every point its end is reached from taken, is told that it holds nothing, once: what its
/// own view got. The other member, the one in the way and one of those round the end stand near it and are not told.
fn told_alone(p: &mut Pair, socket: &str, to: (i64, i64), what: &str) -> Heard {
    let socket = p.y.w.dir.with_file_name(socket);
    let views = Views::of(&p.y.w, &socket, &[1, 2, 0, 4]);
    p.y.walk(&[(1, to)], what);
    pass(&p.y.w, Duration::from_millis(200));
    let written = in_log(&p.y.w, WORD).pop().expect("the world says it");
    // One round the end steps back and forth: every view is told on past the word.
    for z in [-2_600, -2_100] {
        p.y.walk(&[(6, (800, z))], "a step beside them");
    }
    let mut got = views.heard(written.at, WORD);
    println!("K9552 {what}: written {written:?}, heard {got:?}");
    let count: Vec<usize> = got.iter().map(Vec::len).collect();
    assert_eq!(
        count,
        [1, 0, 0, 0],
        "{what}: told to the member it is for, not to the other member, the one in the way or one beside"
    );
    let word = got[0].pop().unwrap();
    assert_eq!(word.fields, written.fields, "{what}: as it was written");
    assert_eq!(word.fields[&3], p.body(0).to_value(), "{what}: whom");
    let holders = Value::Array(vec![p.body(1).to_value()]);
    assert_eq!(word.fields[&7], holders, "{what}: who does hold it");
    word
}

/// A member that holds nothing is told so in its own view, with where to stand and who is in its way: by id, or, for a
/// body it may not see, as somebody. That body's id and its Soul's are then nowhere in what is sent, in what the log
/// keeps of it, nor in what the public stream shows of it.
#[test]
fn i9552_a_member_that_holds_nothing_is_told_so_in_its_own_view_and_nobody_else_is() {
    let (mut p, first) = surrounded("k9552-o");
    let word = told_alone(&mut p, "s", (2_500, -3_500), "all taken");
    assert_eq!(word.fields.get(&8), Some(&first.to_value()), "who it is");

    kept_from_the_crew(&mut p, first);
    let word = told_alone(&mut p, "r", (2_500, -4_000), "one kept from it");
    let somebody = Value::Text(Name::new("souls:somebody").unwrap());
    assert_eq!(word.fields.get(&8), Some(&somebody), "not who it is");
    let hidden = [first, p.y.w.souls[0]];
    let public = in_public(&p.y.w, word.at, WORD);
    let since = |h: &Heard| h.at >= word.at;
    assert!(public.iter().any(since), "SETUP: the public is shown it");
    for (place, told) in [
        ("its view", vec![word.clone()]),
        ("the log", in_log(&p.y.w, WORD)),
        ("the public stream", public),
    ] {
        for h in told.into_iter().filter(since) {
            assert!(
                !h.names(&hidden),
                "{place} holds the hidden one's id: {h:?}"
            );
        }
    }
}
