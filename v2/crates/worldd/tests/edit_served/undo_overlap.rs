//! Something stands by now where an undo puts a thing back: the thing comes back beside it, the answer says where and for
//! what, and the edits before it are taken back too.
use super::*;
use replica::world_model::show;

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

/// What stood in a slot has no other place: with a bicycle there by now, the undo of its removal is refused. The creator
/// moves the bicycle away, which is their newest edit then, so the next undo takes that back and the one after is refused
/// as before: a refusal never says to do that. What it does say leads on.
#[test]
fn i10415_what_a_refused_undo_says_to_do_does_not_lead_back_to_it() {
    const AWAY: [[i64; 2]; 2] = [[45_000, -80_000], [48_000, -80_000]];
    let y = seeded_for("i10415-slot", 2, With::Slot);
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let held = y.other.expect("one in a slot");
    let kind = {
        let (copy, _) = served_copy(&y.w);
        let n = copy.tree().handle(held).and_then(|h| copy.tree().node(h));
        n.expect("it is there").kind().clone()
    };
    let edits = |seq: u64, what: &str, op: Op| {
        let got = member_bay::try_edit_from(&y.w, &y.socket, y.author, seq, &[op], true);
        println!("BESIDE {what}: {} {} {}", got.kind, got.reason, got.detail);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        got.names
    };
    let spot = |[x, z]: [i64; 2]| Spot {
        slot: None,
        position: v3(x * 1_000, 0, z * 1_000),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: y.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(held);
    edits(1, "taken out of its slot", Op::Remove { node });
    rides_to(&y, &mut ada, TO);
    pass(&y.w, Duration::from_secs(2));
    y.until(&server, None);
    let got = ada.act("eden:stand", body_of(&y.w, ada.soul), BTreeMap::new());
    assert_eq!(got.kind, 1, "off it: {got:?}");
    pass(&y.w, Duration::from_secs(2));
    let by = where_is(&y.w, y.bicycle).2;

    let undo = |seq: u64| member_bay::undo_from(&y.w, &y.socket, y.author, seq);
    let refused = |seq: u64| {
        let got = undo(seq);
        println!("BESIDE undone: {} {} {}", got.kind, got.reason, got.detail);
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.overlaps-thing"));
        let (said, next) = got.detail.split_once("; next: ").expect("a next step");
        assert!(said.contains(&show(y.bicycle)), "{said}");
        assert_eq!(next, "bring it back by hand at another place");
    };
    refused(30);
    let (node, at) = (Ref::Node(y.bicycle), spot(AWAY[0]));
    edits(60, "the bicycle moved away", Op::Move { node, at });
    let got = undo(90);
    assert_eq!((got.kind, where_is(&y.w, y.bicycle).2), (1, by), "{got:?}");
    refused(120);
    let place = Op::Place {
        name: 1,
        kind,
        parent: Ref::Node(y.w.ground),
        at: spot(AWAY[1]),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let made = edits(150, "brought back by hand", place)[&1];
    let at = where_is(&y.w, made).2;
    assert_eq!([at.x / 1_000, at.z / 1_000], AWAY[1]);
}

/// Two things that stood through each other when the world was made are in nobody's way: the one that the creator moved
/// away goes back to its very place, after a redo too, and so do both where both were moved.
#[test]
fn i10415_what_stood_through_another_from_the_start_goes_back_to_its_place() {
    const AWAY: [[i64; 2]; 2] = [[45_000, -80_000], [48_000, -80_000]];
    let y = seeded_for("i10415-through", 2, With::Through);
    let _server = y.serve();
    let other = y.other.expect("one through the box");
    let at = || [y.box_, other].map(|id| where_is(&y.w, id).2);
    let first = at();
    let asks = |seq: u64, what: &str, asked: Asked| {
        let got = member_bay::asks_from(&y.w, &y.socket, y.author, seq, &asked);
        println!(
            "THROUGH {what}: {} {} {}; {:?}",
            got.kind,
            got.reason,
            got.detail,
            at()
        );
        assert_eq!((got.kind, got.left.len()), (1, 0), "{what}: {got:?}");
        assert_eq!(got.detail, "", "{what}");
    };
    assert_eq!(y.put(1, "the box, away", AWAY[0]).kind, 1);
    asks(30, "undone", Asked::Undo);
    assert_eq!(at(), first);
    asks(60, "done again", Asked::Redo);
    let (node, there) = (Ref::Node(other), AWAY[1].map(|v| v * 1_000));
    let spot = Spot {
        slot: None,
        position: v3(there[0], 0, there[1]),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: y.w.ground,
            height: 0,
        },
    };
    let moved = [Op::Move { node, at: spot }];
    let got = member_bay::try_edit_from(&y.w, &y.socket, y.author, 90, &moved, true);
    assert_eq!(got.kind, 1, "the other, away: {got:?}");
    asks(120, "the other, undone", Asked::Undo);
    asks(150, "the box, undone again", Asked::Undo);
    assert_eq!(at(), first);
}
