//! #12146: two who offer each other something at the same moment. The same activity offered back is a yes to the offer
//! that is open already: one activity, both in it, for whatever is played by two or more (a handshake and a partner
//! dance here). Of two different ones each stands until one is said yes to; what goes on until somebody leaves it then
//! ends the other's offer in the same entry, and a yes to that one too is told they are together already. Following is
//! one-sided, an offer to several asks others too, and a third one's offer is its own: all these stay as they are.

use super::*;

/// The fields of each event `what` in the log, with the entry's number.
fn told(run: &Run, what: &str) -> Vec<(u64, BTreeMap<u64, Value>)> {
    (run.entries().into_iter())
        .flat_map(|e| {
            let n = e.envelope.sequence;
            e.events.into_iter().flatten().map(move |v| (n, v))
        })
        .filter(|(_, v)| v.name.as_str() == what)
        .map(|(n, v)| (n, v.fields))
        .collect()
}

/// How often the log says `what`.
fn times(run: &Run, what: &str) -> usize {
    told(run, what).len()
}

/// The nodes of `kind` the log made, and those of them it removed.
fn made(run: &Run, plain: &str) -> (Vec<Id>, Vec<Id>) {
    let (mut made, mut gone) = (Vec::new(), Vec::new());
    for e in run.entries() {
        let Body::Changes(cs) = &e.body else {
            continue;
        };
        for c in cs {
            match &c.change {
                Change::Create { node, kind, .. } if kind.as_str() == full(plain) => {
                    made.push(*node);
                }
                Change::Remove { node } if made.contains(node) => gone.push(*node),
                _ => {}
            }
        }
    }
    (made, gone)
}

/// The bodies the last list of members of `activity` names, in order.
pub(super) fn members(run: &Run, activity: Id) -> Vec<Id> {
    let mut last = Vec::new();
    for e in run.entries() {
        let Body::Changes(cs) = &e.body else {
            continue;
        };
        for c in cs {
            let all = match &c.change {
                Change::Create { node, fields, .. } if *node == activity => {
                    fields.get(&replica::activity::F_MEMBERS)
                }
                Change::Set {
                    node, field, to, ..
                } if *node == activity && *field == replica::activity::F_MEMBERS => Some(to),
                _ => None,
            };
            if let Some(Value::Array(all)) = all {
                last = (all.iter())
                    .map(|m| match m {
                        Value::Array(m) => read_id(&m[1]).unwrap(),
                        other => panic!("a member: {other:?}"),
                    })
                    .collect();
            }
        }
    }
    last
}

/// The same handshake, and the same partner dance, offered both ways: the later offer is the yes to the earlier one,
/// whoever is first. One activity is made, both are in it, and it begins at once.
#[test]
fn i12146_the_same_offered_back_is_a_yes() {
    for kind in [W_HANDSHAKE, PAIRS] {
        for (first, then) in [(1, 2), (2, 1)] {
            let run = serve(&format!("back-{}-{first}", kind.len()));
            let (mut a, mut b) = (run.client(first), run.client(then));
            let offer = run.created(&a.offer(kind, then).expect("offered"));
            b.offer(kind, first).expect("offered back");
            assert_eq!(made(&run, kind).0, [offer], "{kind}: one activity");
            assert_eq!(members(&run, offer), [soul(first), soul(then)], "{kind}");
            assert!(
                until(&run, |r| times(r, "souls:activity-started") == 1),
                "{kind}: it began"
            );
            assert!(
                until(&run, |r| {
                    let all = r.touches();
                    [first, then]
                        .iter()
                        .all(|n| all.iter().any(|t| t.0 == soul(*n)))
                }),
                "{kind}: both make its move"
            );
            assert_eq!(times(&run, "souls:activity-joined"), 1, "{kind}: once");
            run.stop();
        }
    }
}

/// Who offered it back and then says yes to the other's as well is in it already: told so, not refused, and nothing is
/// written of it but that word.
#[test]
fn i12146_a_yes_after_the_same_offer_is_told_they_are_together() {
    let run = serve("back-yes");
    let (mut a, mut b) = (run.client(1), run.client(2));
    let offer = run.created(&a.offer(PAIRS, 2).expect("offered"));
    b.offer(PAIRS, 1).expect("offered back");
    b.act("activity:accept", Some(offer), &[])
        .expect("told, not refused");
    let all = told(&run, "souls:already-together");
    assert_eq!(all.len(), 1);
    assert_eq!(read_id(&all[0].1[&1]).unwrap(), offer);
    assert_eq!(members(&run, offer), [soul(1), soul(2)]);
    run.stop();
}

/// Two different dances, offered both ways, and a yes to one while the yes-sayer's own offer is still open: nothing has
/// to be taken back first. Its own offer ends with it, named in the same event; the other's yes to that one, sent at the
/// same moment, is told they dance together already. One dance goes on.
#[test]
fn i12146_a_yes_ends_ones_own_offer_of_something_else() {
    let run = serve("two-dances");
    let (mut a, mut b) = (run.client(1), run.client(2));
    let pairs = run.created(&a.offer(PAIRS, 2).expect("offered"));
    let ring = run.created(&b.offer(RING, 1).expect("another offered"));
    assert_ne!(pairs, ring);
    a.act("activity:accept", Some(ring), &[])
        .expect("accepted, its own offer still open");
    let joined = told(&run, "souls:activity-joined");
    assert_eq!(joined.len(), 1);
    assert_eq!(read_id(&joined[0].1[&1]).unwrap(), ring);
    assert_eq!(
        joined[0].1.get(&3),
        Some(&Value::Array(vec![pairs.to_value()])),
        "the offer that ended with it is named"
    );
    assert_eq!(made(&run, PAIRS), (vec![pairs], vec![pairs]));
    b.act("activity:accept", Some(pairs), &[])
        .expect("told, not refused");
    let all = told(&run, "souls:already-together");
    assert_eq!(all.len(), 1);
    assert_eq!(read_id(&all[0].1[&1]).unwrap(), ring, "in the ring dance");
    assert_eq!(read_id(&all[0].1[&2]).unwrap(), pairs, "as to that offer");
    assert_eq!(times(&run, "souls:activity-started"), 1);
    assert_eq!(members(&run, ring), [soul(2), soul(1)]);
    // Once that dance is over a yes to the offer that ended is refused, as to any that was taken back.
    // #12053: one leaves, and it is over for the other as well.
    a.act("activity:leave", Some(ring), &[]).expect("left");
    assert_eq!(run.lefts(), 2, "over for both");
    let late = b.act("activity:accept", Some(pairs), &[]);
    assert!(
        late.as_ref().is_err_and(|r| r.contains("offer-withdrawn")),
        "{late:?}"
    );
    run.stop();
}

/// What is over by itself ends nobody's offer: a yes to a handshake leaves the dance one has offered open, and the yes
/// to it afterwards begins it.
#[test]
fn i12146_a_handshake_leaves_the_other_offer_open() {
    let run = serve("handshake-first");
    let (mut a, mut b) = (run.client(1), run.client(2));
    let dance = run.created(&a.offer(PAIRS, 2).expect("offered"));
    let shake = run.created(&b.offer(W_HANDSHAKE, 1).expect("offered"));
    a.act("activity:accept", Some(shake), &[])
        .expect("accepted");
    assert!(until(&run, |r| r.lefts() == 2), "the handshake is over");
    assert!(made(&run, PAIRS).1.is_empty(), "the dance is still offered");
    b.act("activity:accept", Some(dance), &[])
        .expect("accepted");
    assert!(until(&run, |r| members(r, dance) == [soul(1), soul(2)]
        && times(r, "souls:activity-started") == 2));
    run.stop();
}

/// What stays two offers: another activity; a follow, in which each asks to go behind the other; an offer that asks
/// somebody else as well; and a third one's.
#[test]
fn i12146_what_is_not_the_same_stays_an_offer_of_its_own() {
    let several = |c: &mut Client, kind: &str, to: &[u64]| {
        c.act(
            "activity:offer",
            Some(ground()),
            &[
                (1, Value::Text(name(&full(kind)))),
                (2, Value::Text(name(GIVER))),
                (
                    3,
                    Value::Array(to.iter().map(|n| soul(*n).to_value()).collect()),
                ),
            ],
        )
    };
    let run = serve("not-the-same");
    let (mut a, mut b, mut c) = (run.client(1), run.client(2), run.client(3));
    let mut open = BTreeSet::new();
    open.insert(run.created(&a.offer(W_HANDSHAKE, 2).expect("offered")));
    open.insert(run.created(&b.offer(W_HUG, 1).expect("another")));
    open.insert(run.created(&a.offer(FOLLOW, 2).expect("offered")));
    open.insert(run.created(&b.offer(FOLLOW, 1).expect("the other way round")));
    open.insert(run.created(&a.offer(PAIRS, 2).expect("offered")));
    open.insert(run.created(&several(&mut b, PAIRS, &[1, 3]).expect("to two")));
    open.insert(run.created(&c.offer(PAIRS, 1).expect("a third")));
    assert_eq!(open.len(), 7);
    assert_eq!(times(&run, "souls:activity-joined"), 0);
    assert!(run.touches().is_empty(), "nobody moved");
    run.stop();
}

/// Too far apart for it, the offer back is refused as the yes it is, and the first one stays open.
#[test]
fn i12146_offered_back_from_too_far_is_told_so() {
    let run = serve("back-far");
    let (mut a, mut c) = (run.client(1), run.client(3));
    let offer = run.created(&a.offer(W_HANDSHAKE, 3).expect("offered"));
    let far = c.offer(W_HANDSHAKE, 1);
    assert!(
        far.as_ref().is_err_and(|r| r.contains("together.too-far")),
        "{far:?}"
    );
    assert_eq!(made(&run, W_HANDSHAKE), (vec![offer], vec![]));
    c.act("activity:decline", Some(offer), &[])
        .expect("still open");
    run.stop();
}
