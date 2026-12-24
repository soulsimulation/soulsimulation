//! Something stands by now where an undo puts a thing back: the thing comes back beside it, the answer says where and for
//! what, and the edits before it are taken back too.
use super::*;

/// A creator moves a box to where a Soul rides to later, and away again. The undo of the last move puts it beside the
/// bicycle that stands there by now; an edit that would stand it there is refused. The redo and the move before are as
/// ever.
#[test]
fn i10415_what_comes_back_to_where_a_bicycle_stands_stands_beside_it() {
    const AWAY: [i64; 2] = [45_000, -80_000];
    let y = seeded("i10415-beside");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let first = where_is(&y.w, y.box_).2;
    for (seq, what, to) in [(1, "the box, there", TO), (30, "and away", AWAY)] {
        assert_eq!(y.put(seq, what, to).kind, 1, "{what}");
    }
    rides_to(&y, &mut ada, TO);
    pass(&y.w, Duration::from_secs(2));
    y.until(&server, None);
    let got = ada.act("eden:stand", body_of(&y.w, ada.soul), BTreeMap::new());
    assert_eq!(got.kind, 1, "off it: {got:?}");
    pass(&y.w, Duration::from_secs(2));
    let by = where_is(&y.w, y.bicycle).2;
    let got = y.put(60, "the box, by hand", TO);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.overlaps-thing"));

    let asks = |seq: u64, what: &str, asked: Asked| {
        let got = member_bay::asks_from(&y.w, &y.socket, y.author, seq, &asked);
        let at = where_is(&y.w, y.box_).2;
        println!(
            "BESIDE {what}: {} {} {}; the box at {at:?}, the bicycle at {by:?}",
            got.kind, got.reason, got.detail
        );
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        (got, [at.x / 1000, at.z / 1000])
    };
    let far = |[x, z]: [i64; 2]| ((x - TO[0]).pow(2) + (z - TO[1]).pow(2)).isqrt();
    let (got, at) = asks(90, "undone", Asked::Undo);
    let names = |got: &Got| {
        let taken = (
            "place".to_owned(),
            None,
            "taken".to_owned(),
            Some(y.bicycle),
        );
        let left = got.left.iter().cloned();
        let left: Vec<_> = left.map(|(id, f, n, w, o)| (id, (f, n, w, o))).collect();
        assert_eq!(left, [(y.box_, taken)]);
    };
    names(&got);
    assert!(got.detail.contains(" m beside its place, at ("), "{got:?}");
    assert!((1..=3_000).contains(&far(at)), "{at:?}");
    let (_, back) = asks(120, "done again", Asked::Redo);
    assert_eq!(back, AWAY);
    let (got, again) = asks(150, "undone again", Asked::Undo);
    names(&got);
    assert!((1..=3_000).contains(&far(again)), "{again:?}");
    let (got, at) = asks(180, "the move before, undone", Asked::Undo);
    assert_eq!((at, got.left.len()), ([first.x / 1000, first.z / 1000], 0));
}
