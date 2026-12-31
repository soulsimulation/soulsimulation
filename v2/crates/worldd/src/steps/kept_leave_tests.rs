use super::*;
use replica::effects::{Body, Change, ChangeRec, Envelope, Rest};
use replica::ids::{Scope, Version};
use replica::intents::{Intent, Target};

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

fn leave_request(actor: Actor, body: Option<Id>, crew: Id) -> Intent {
    let scope = Scope([7; 16]);
    Intent {
        actor,
        verb: Name::new("activity:leave").unwrap(),
        target: Some(Target::Node(crew)),
        parameters: BTreeMap::new(),
        sequence: 4,
        basis: Version {
            lineage: scope,
            zone: Id::new(scope, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: 1_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body,
        reflex: false,
    }
}

/// A hold site's new row for `act` on `crew`, its answer empty, as the engine writes it.
fn kept_row(act: &Act, crew: Id) -> Vec<Effect> {
    vec![Effect {
        envelope: Envelope {
            sequence: 1,
            at: 0,
            cause: Cause::Intent(act.id),
            actor: Actor::Soul(act.soul),
            audience: replica::world_model::Audience::Everyone,
            node: crew,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: crew,
                field: F_PARKED_LEAVES,
                to: parked_value(&[(act.clone(), Value::Array(Vec::new()))]),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    }]
}

fn filled(effects: &[Effect]) -> Value {
    let Body::Changes(cs) = &effects[0].body else {
        panic!("changes")
    };
    let Change::Set { to, .. } = &cs[0].change else {
        panic!("a set")
    };
    to.clone()
}

/// A creator driving a body asks its leave (`answers` makes its act's Soul the body). At a hold site its row's
/// answer is filled at the commit and read back as a Soul's own is: the leave is kept, never refused for its
/// answer. One whose answer names another body is still refused.
#[test]
fn a_creator_driven_bodys_kept_leave_is_answered_as_a_souls_is() {
    let (intent, body, crew, creator) = (id(1), id(2), id(3), id(9));
    let act = Act {
        id: intent,
        soul: body,
        body,
        verb: Verb::Leave,
        target: Some(crew),
        params: BTreeMap::new(),
    };
    let answer = PendingLeaveAnswer {
        intent,
        body,
        key: vec![1],
        request: leave_request(Actor::Creator(creator), Some(body), crew),
    };
    let mut effects = kept_row(&act, crew);
    append_member_leave_answers(&mut effects, |i| (i == intent).then(|| answer.clone()))
        .expect("a creator-driven leave is kept with its answer");
    let rows = read_parked(&filled(&effects)).expect("the row reads back as a restart reads it");
    assert_eq!(rows.len(), 1);
    assert_eq!(leave_ids(&rows[0].0), leave_ids(&act));
    assert_eq!(rows[0].1, answer);
    // A Soul's own leave, as before.
    let soul = id(5);
    let own = Act {
        soul,
        ..act.clone()
    };
    let mut effects = kept_row(&own, crew);
    let answer_own = PendingLeaveAnswer {
        request: leave_request(Actor::Soul(soul), None, crew),
        ..answer.clone()
    };
    append_member_leave_answers(&mut effects, |_| Some(answer_own.clone())).unwrap();
    // Another body's request never answers this leave.
    let mut effects = kept_row(&act, crew);
    let other = PendingLeaveAnswer {
        body: id(6),
        ..answer
    };
    assert!(append_member_leave_answers(&mut effects, |_| Some(other.clone())).is_err());
}
