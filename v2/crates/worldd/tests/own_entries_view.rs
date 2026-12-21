//! #9143: what an order tells its own Soul (`sim::orders::TO_ITS_SOUL`: its record, the place in a line it is told,
//! what it is offered and its end) names the order in field 1 and no body. The view tier sends such an entry to the
//! Soul of the body it is written on and to nobody else, however near. Before, they were sent to nobody. An entry
//! that names a body in field 1 goes to those near that body, as it did; any other that names none, to nobody.
//! #9271: it goes in the queue of things addressed to one Soul, so once at every level of the view, those a crowd
//! lowers it to included; and it names a thing in a closed container where that container shows it to this Soul.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Part, Rest,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope as IdScope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::views::Level;
use replica::world_model::{Audience, End};
use worldd::closed::Closed;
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
    for level in [Level::Full, Level::Sampled, Level::Outline, Level::Counts] {
        what_an_order_tells_goes_to_its_soul_alone(level);
    }
}

fn what_an_order_tells_goes_to_its_soul_alone(level: Level) {
    // What a body's detail reaches at this level: `outline` and `counts` send none.
    let detail = usize::from(matches!(level, Level::Full | Level::Sampled));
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
                level,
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
        println!("{level:?} {word}: sent [to the one who waits, to the one near it] {sent:?}");
        assert_eq!(
            sent,
            [1, 0],
            "{level:?} {word}: its own Soul, once, and nobody near"
        );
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
        sent, [detail; 2],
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

/// #9271: an order for a thing in a closed container. The world writes its entries for the body alone (#9055), and the
/// tier keeps the thing's name from whom the container hides it. A Soul the container shows its inside to is told the
/// order whole, the thing named, or its client could not tell what it waits for; one it does not is told nothing of it.
#[test]
fn i9271_an_order_for_a_thing_its_soul_sees_in_a_closed_container_names_it() {
    const SHED: &str =
        "test:shed@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb3";
    const SEAT: &str =
        "test:seat@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb4";
    let rule = r#"{"kind": "test:shed", "closed": {"audience": {"rule": "linked", "link": "opener"}, "fields": []}}"#;
    let rule = replica::rules::json::parse(rule).expect("a rule");
    let (floor, shed, seat) = (id(1), id(4), id(5));
    let (opener, other) = ((id(2), id(20)), (id(3), id(21)));
    let make = |node: Id, kind: &str, under: Id, x: i64| Change::Create {
        node,
        kind: name(kind),
        pose: Pose {
            frame: Frame {
                node: under,
                slot: None,
            },
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: under,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let link = |link: Id, ty: &str, ends: [Id; 2]| Change::Link {
        link,
        ty: name(ty),
        ends,
        owner: End::First,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let mut hub = Hub::new();
    hub.closed(&Closed::of(&[("test:shed".to_owned(), rule)]));
    let start = effect(
        0,
        floor,
        Actor::World,
        vec![
            make(opener.0, BODY, floor, 0),
            make(other.0, BODY, floor, 600_000),
            make(shed, SHED, floor, 2_000_000),
            make(seat, SEAT, shed, 0),
            link(id(30), "souls:body-of", [opener.0, opener.1]),
            link(id(31), "souls:body-of", [other.0, other.1]),
            link(id(32), "test:opener", [shed, opener.0]),
        ],
        None,
    );
    hub.tick(&part(&[start])).expect("the start");
    let subs = [opener, other].map(|(body, soul)| {
        let r = Request {
            scopes: vec![Scope::Follow(body)],
            level: Level::Outline,
            budget: 1_000_000,
        };
        hub.subscribe_as(r, BTreeSet::from([body, soul]))
            .expect("subscribed")
    });
    let thing = encode(&seat.to_value()).expect("an id");
    for (sequence, (body, soul), sent) in [(1, opener, [1, 0]), (2, other, [0, 0])] {
        subs.map(|s| hub.drain(s));
        // `souls:order`: field 1 the order, 2 its verb, 3 the thing.
        let mut e = told(sequence, body, "souls:order", id(50), Audience::Of(body));
        e.envelope.actor = Actor::Soul(soul);
        let events = e.events.as_mut().expect("its event");
        events[0].fields = BTreeMap::from([
            (1, id(50).to_value()),
            (2, Value::Text(name("souls:queue"))),
            (3, seat.to_value()),
        ]);
        hub.tick(&part(&[e])).expect("the entry");
        let named = subs.map(|s| {
            let items = hub.drain(s);
            let names = |o: &[u8]| o.windows(thing.len()).any(|w| w == thing);
            items.iter().filter(|o| names(&o.bytes)).count()
        });
        println!(
            "an order of {body:?} for the seat in the shed: named to [opener, other] {named:?}"
        );
        assert_eq!(named, sent);
    }
}
