//! #9143: what an order tells its own Soul (`sim::orders::TO_ITS_SOUL`: its record, the place in a line it is told,
//! what it is offered and its end) names the order in field 1 and no body. The view tier sends such an entry to the
//! Soul of the body it is written on and to nobody else, however near. Before, they were sent to nobody. An entry
//! that names a body in field 1 goes to those near that body, as it did; any other that names none, to nobody.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Part, Rest,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope as IdScope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::views::Level;
use replica::world_model::Audience;
use worldd::views::subscription::{Hub, Request, Scope};

const BODY: &str =
    "souls:body@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb2";

fn id(n: u64) -> Id {
    Id::new(IdScope([0x8e; 16]), n).expect("an id")
}

fn name(s: &str) -> Name {
    Name::new(s).expect("a name")
}

fn part(effects: &[Effect]) -> Part {
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"9143-own-entries").to_bytes()),
        ),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ]));
    Part::read(&encode(&v).expect("bytes")).expect("a part")
}

fn effect(
    sequence: u64,
    node: Id,
    actor: Actor,
    changes: Vec<Change>,
    events: Option<Vec<Event>>,
) -> Effect {
    Effect {
        envelope: Envelope {
            sequence,
            at: 1_000_000 * (sequence as i64 + 1),
            cause: Cause::World,
            actor,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        ),
        events,
        rest: Rest::new(),
    }
}

/// Whether `bytes` holds `word`.
fn holds(bytes: &[u8], word: &str) -> bool {
    bytes.windows(word.len()).any(|w| w == word.as_bytes())
}

/// An entry on `node` with no changes and one event `word` whose field 1 is `one`.
fn told(sequence: u64, node: Id, word: &str, one: Id, audience: Audience) -> Effect {
    let mut e = effect(
        sequence,
        node,
        Actor::Soul(id(20)),
        Vec::new(),
        Some(vec![Event {
            name: name(word),
            fields: BTreeMap::from([(1, one.to_value()), (2, Value::Uint(1))]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
    );
    e.envelope.cause = Cause::Intent(id(50));
    e.envelope.audience = audience;
    e
}

#[test]
fn i9143_what_an_order_tells_its_soul_goes_to_the_soul_of_its_body_alone() {
    let (floor, waiter, near, order) = (id(1), id(2), id(3), id(50));
    let create = |n: Id, x: i64| Change::Create {
        node: n,
        kind: name(BODY),
        pose: Pose {
            frame: Frame {
                node: floor,
                slot: None,
            },
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: floor,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let mut hub = Hub::new();
    // The one who waits and one who stands 600 mm from it.
    let start: Vec<Effect> = [waiter, near]
        .iter()
        .enumerate()
        .map(|(k, n)| {
            effect(
                k as u64,
                floor,
                Actor::World,
                vec![create(*n, k as i64 * 600_000)],
                None,
            )
        })
        .collect();
    hub.tick(&part(&start)).expect("the start");
    let sub = |hub: &mut Hub, n: Id| {
        hub.subscribe_as(
            Request {
                scopes: vec![Scope::Follow(n)],
                level: Level::Full,
                budget: 1_000_000,
            },
            BTreeSet::from([n]),
        )
        .expect("subscribed")
    };
    let subs = [sub(&mut hub, waiter), sub(&mut hub, near)];
    hub.tick(&part(&[effect(2, floor, Actor::World, Vec::new(), None)]))
        .expect("a second on");
    for s in subs {
        hub.drain(s);
    }
    assert!(
        hub.interest(subs[1]).expect("a set").contains(&waiter),
        "the one who waits is in the other's set"
    );
    let got = |hub: &mut Hub, e: Effect, word: &str| {
        hub.tick(&part(&[e])).expect("the entry");
        subs.map(|s| {
            hub.drain(s)
                .iter()
                .filter(|o| holds(&o.bytes, word))
                .count()
        })
    };
    // Field 1 names the order, no body: the waiter's Soul alone, whether the entry is for everyone or for its body.
    for (sequence, word, audience) in [
        (3, "souls:order", Audience::Everyone),
        (4, sim::orders::PLACE, Audience::Everyone),
        (5, sim::orders::TAKE, Audience::Everyone),
        (6, "souls:order-ended", Audience::Of(waiter)),
    ] {
        let sent = got(
            &mut hub,
            told(sequence, waiter, word, order, audience),
            word,
        );
        println!("{word}: sent [to the one who waits, to the one near it] {sent:?}");
        assert_eq!(sent, [1, 0], "{word}: its own Soul, once, and nobody near");
    }
    // Field 1 names the body: those near it too, as before.
    let word = sim::orders::MAKE_WAY;
    let sent = got(
        &mut hub,
        told(7, waiter, word, waiter, Audience::Everyone),
        word,
    );
    println!("{word}, naming the body: sent {sent:?}");
    assert_eq!(
        sent,
        [1, 1],
        "an entry that names a body is its neighbours' too"
    );
    // Another entry on the body that names no body (an order's input, a wind-down word): nobody's, as before.
    for (sequence, word) in [(9, "souls:order-input"), (10, "souls:idle")] {
        let sent = got(
            &mut hub,
            told(sequence, waiter, word, order, Audience::Everyone),
            word,
        );
        assert_eq!(sent, [0, 0], "{word} is not on the list: sent to nobody");
    }
    // Written on a thing, naming no body: nobody's, as before.
    let word = sim::orders::PLACE;
    let sent = got(
        &mut hub,
        told(8, floor, word, order, Audience::Everyone),
        word,
    );
    assert_eq!(sent, [0, 0], "one written on no body is sent to nobody");
}
