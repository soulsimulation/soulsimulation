//! #7773: a crew one of whose bodies is not back at a restart, still carrying its load. Nobody is taken out of it before
//! the load is down; then only the one without its claims is, by the world, told why; the other holds on with its own.
//! #10060: and a crew that carries over a restart has the ends it had.
use super::turning::support_tests::fixture;
use super::*;
use replica::encode::Value;
use replica::pose::Vec3;
use sim::activity::{CLAIMS_NOT_RESTORED, ENDED};

/// What the entries say of each member leaving `crew`: who acted, and whether a cause but the world is named.
fn leaves(out: &[Effect], crew: Id) -> Vec<(Actor, Cause)> {
    out.iter()
        .filter(|e| {
            e.envelope.node == crew
                && e.events
                    .iter()
                    .flatten()
                    .any(|v| v.name.as_str() == "souls:activity-left")
        })
        .map(|e| (e.envelope.actor, e.envelope.cause))
        .collect()
}

/// The bodies told that their part in `crew` ended, and why.
fn told(out: &[Effect], crew: Id) -> Vec<(Id, String)> {
    out.iter()
        .flat_map(|e| e.events.iter().flatten().map(|v| (e.envelope.node, v)))
        .filter(|(_, v)| v.name.as_str() == ENDED && v.fields.get(&1) == Some(&crew.to_value()))
        .filter_map(|(at, v)| match v.fields.get(&2) {
            Some(Value::Text(t)) => Some((at, t.as_str().to_owned())),
            _ => None,
        })
        .collect()
}

#[test]
fn i7773_a_crew_a_body_is_left_out_of_lowers_its_load_before_that_one_is_let_go() {
    // A stranger under the load keeps it held; without one it goes down.
    for stranger in [None, Some(Vec3::ZERO)] {
        for out in 0..2 {
            let (mut e, mut tree, mut c, act) = fixture(stranger, 400_000);
            let crew = act.target.unwrap();
            let load = e.carries[&crew].board;
            let members = e.activities.members(crew).unwrap().to_vec();
            let bodies: Vec<Id> = members.iter().map(|m| m.body).collect();
            let ask = Ask {
                soul: members[0].soul,
                intent: act.id,
                at: 5_000_000,
            };
            e.activities.next = tree.next();
            e.activities.start(&mut tree, &mut c, ask, crew).unwrap();
            let (gone, stays) = (bodies[out], bodies[1 - out]);

            // The restart: no carry is stored, no claim runs, and one body is not back.
            e.carries.clear();
            for d in c.claims(stays).unwrap().running().clone().into_keys() {
                c.release(stays, d).unwrap();
            }
            assert!(c.remove(gone));
            e.restore(&tree, &mut c, &mut Slots::new()).unwrap();
            assert_eq!(e.riding, [(crew, load)], "still carrying");
            assert!(!c.claims(stays).unwrap().running().is_empty());
            assert_eq!(e.activities.holder(stays), Some(crew));
            assert_eq!(e.activities.holder(gone), None);
            assert!(!e.activities.finishing(), "it does not end as a touch does");

            let now = 6_000_000;
            let waits = |e: &mut Engine, tree: &Tree, c: &mut Controller| {
                assert!(!e.withdrawing(), "nobody is let go yet");
                e.withdraw_members(tree, c, now);
                assert_eq!(leaves(&e.out, crew), [], "with its load in its hands");
                assert_eq!(e.activities.members(crew).unwrap().len(), 2);
            };
            waits(&mut e, &tree, &mut c);
            e.activities.next = tree.next();
            e.rider_before_departure(&mut tree, &c, crew, now);
            assert!(e.riding.is_empty());
            println!(
                "i7773: stranger {stranger:?} out {out}: lowering {} held over {}",
                e.carries.contains_key(&crew),
                e.kept.contains_key(&crew)
            );
            if e.carries.contains_key(&crew) {
                waits(&mut e, &tree, &mut c);
            }
            // The load is down, where the crew had it.
            if let Some(mut carry) = e.carries.remove(&crew) {
                let transfer = e.mint.mint().unwrap();
                let n = tree.node(tree.handle(crew).unwrap()).unwrap();
                let here = n.place().map(|p| (p.position, p.orientation));
                carry
                    .set_down_here(&mut tree, now, carry.ground, here, transfer)
                    .unwrap();
            }
            assert_ne!(
                tree.node(tree.handle(load).unwrap()).unwrap().parent(),
                Some(crew)
            );
            e.out.clear();
            e.activities.stream.clear();
            assert!(e.withdrawing());
            e.withdraw_members(&tree, &mut c, now);
            assert_eq!(leaves(&e.out, crew), [(Actor::World, Cause::World)]);
            assert_eq!(told(&e.out, crew), [(gone, CLAIMS_NOT_RESTORED.to_owned())]);
            let left: Vec<Id> = e
                .activities
                .members(crew)
                .unwrap()
                .iter()
                .map(|m| m.body)
                .collect();
            assert_eq!(left, [stays]);
            assert!(!c.claims(stays).unwrap().running().is_empty());
            assert!(!e.withdrawing(), "said once");
        }
    }
}

/// #10060: the second to join held the load first, so it is the front of their carry. It still is after a restart, which
/// reads it from the holds their node keeps, and until the load is out of their hands; then they are read as they joined.
#[test]
fn i10060_a_crew_carries_over_a_restart_with_the_ends_it_had() {
    let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
    let crew = act.target.unwrap();
    let load = e.carries[&crew].board;
    let read = |e: &Engine| -> Vec<Id> {
        let m = e.activities.members(crew).unwrap();
        m.iter().map(|m| m.body).collect()
    };
    let joined = read(&e);
    let first = e.activities.members(crew).unwrap()[0].clone();
    e.keep_ends(&tree, crew, load);
    assert_eq!(e.activities.carried_as().count(), 0, "held as they joined");

    let mut holds = holds_on(&tree, crew).unwrap();
    holds.holds.reverse();
    e.activities.next = tree.next();
    let word = (5_000_000, Actor::World, Cause::World);
    (e.activities)
        .carry_grips(&mut tree, crew, &holds, word)
        .unwrap();
    e.keep_ends(&tree, crew, load);
    let held = [joined[1], joined[0]];
    assert_eq!(read(&e), held, "as they hold it");
    let ask = Ask {
        soul: first.soul,
        intent: act.id,
        at: 5_000_000,
    };
    e.activities.next = tree.next();
    e.activities.start(&mut tree, &mut c, ask, crew).unwrap();

    // The restart: nothing is stored of the carry but its nodes.
    e.carries.clear();
    for b in &joined {
        for d in c.claims(*b).unwrap().running().clone().into_keys() {
            c.release(*b, d).unwrap();
        }
    }
    e.restore(&tree, &mut c, &mut Slots::new()).unwrap();
    assert_eq!(e.riding, [(crew, load)], "still carrying");
    assert_eq!(read(&e), held, "read back from their node");
    e.ends_over();
    assert_eq!(read(&e), held, "and kept until the load is found");
    e.activities.next = tree.next();
    e.rider_before_departure(&mut tree, &c, crew, 6_000_000);
    assert!(e.riding.is_empty() && e.carries.contains_key(&crew));
    e.ends_over();
    assert_eq!(read(&e), held, "and while they carry it");

    e.carries.remove(&crew);
    e.ends_over();
    assert_eq!(read(&e), joined, "out of their hands");
}
