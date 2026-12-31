use super::*;

#[test]
fn actual_holders_exclude_released_and_stale_contacts_and_plain_members() {
    use sim::activity::carry::grips::{self, Hold, Holds};
    let mut imported = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let activity = imported.nodes["world"];
    let id = |n| Id::new(Scope([0x4c; 16]), n).unwrap();
    let (holder, departed, member) = (id(1), id(2), id(3));
    let groups = vec![(activity, vec![holder, member])];
    assert!(
        actual_holders(&imported.tree, &groups).is_empty(),
        "membership is not holding"
    );
    let header = import_eden::header(activity, &imported.rules).unwrap();
    let mut contacts = Holds {
        load: imported.nodes["building"],
        phase: grips::HELD.into(),
        since: 0,
        until: None,
        holds: [holder, departed]
            .into_iter()
            .map(|body| Hold {
                body,
                grip: "test".into(),
                at: Vec3::ZERO,
                hands: [Vec3::ZERO; 2],
            })
            .collect(),
    };
    for phase in [grips::HELD, grips::RELEASED, grips::CARRY] {
        contacts.phase = phase.into();
        let mut envelope = Clock::own(activity, 0);
        envelope.sequence = imported.tree.next();
        let effect = Effect {
            envelope,
            body: Body::Changes(recs_of(vec![Change::Set {
                node: activity,
                by: None,
                field: grips::F_GRIPS,
                to: Value::Map(contacts.fields(activity).unwrap()),
            }])),
            events: None,
            rest: Rest::new(),
        };
        imported
            .tree
            .apply(&header, &part_of(&header, &[effect]).unwrap())
            .unwrap();
        let got = actual_holders(&imported.tree, &groups);
        if phase == grips::RELEASED {
            assert!(
                got.is_empty(),
                "release retains contact data but removes protection"
            );
        } else {
            assert_eq!(
                got,
                [holder].into(),
                "stale departed contact and plain member are not holders"
            );
        }
        assert!(
            actual_holders(&imported.tree, &[]).is_empty(),
            "ended activity's contacts are stale"
        );
    }
}

/// 0.132 A2-3: the entry for a body the world stepped aside names the world as its actor and cause, is on the
/// body moved, and its event names the body, the walker it made way for, and where it stood and goes.
#[test]
fn a_body_stepped_aside_is_the_worlds_entry() {
    let (walker, body) = (
        Id::new(Scope([0x4a; 16]), 1).unwrap(),
        Id::new(Scope([0x4a; 16]), 2).unwrap(),
    );
    let e = made_way_entry(
        7_000_000,
        walker,
        body,
        Vec3::new(1_000_000, 0, -500_000),
        Vec3::new(1_000_000, 0, 160_000),
    );
    assert_eq!(e.envelope.actor, Actor::World);
    assert_eq!(e.envelope.cause, Cause::World);
    assert_eq!((e.envelope.node, e.envelope.at), (body, 7_000_000));
    let [ev] = e.events.as_deref().expect("an event") else {
        panic!("one event")
    };
    assert_eq!(ev.name.as_str(), MADE_WAY);
    assert_eq!(ev.fields[&1], body.to_value());
    assert_eq!(ev.fields[&2], walker.to_value());
    assert_eq!(
        ev.fields[&3],
        Value::Array(vec![
            Value::Uint(1_000_000),
            Value::Uint(0),
            Value::Nint(499_999)
        ])
    );
}
