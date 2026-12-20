//! #8853: the world's `souls:make-way` for a body standing still in the way of a sit that waits is written on the node
//! of the one who waits, for everyone. This shows the still body's own Soul receives it in its stream: the one who
//! waits stands by it, so is in its interest set. Both shapes: the world's own entry (a form's sit, a bare sit) and a
//! queue head's, written under its order.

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
const WORD: &str = "souls:make-way";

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
            Value::Bytes(Hash::of(Purpose::Fixture, b"8853-make-way").to_bytes()),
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

#[test]
fn i8853_the_still_bodys_soul_receives_the_make_way_written_on_the_one_who_waits() {
    let (floor, waiter, still, thing) = (id(1), id(2), id(3), id(9));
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
    // The one who waits and the one in its way, 600 mm apart.
    let start: Vec<Effect> = [waiter, still]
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
    let subs = [sub(&mut hub, waiter), sub(&mut hub, still)];
    hub.tick(&part(&[effect(2, floor, Actor::World, Vec::new(), None)]))
        .expect("a second on");
    for s in subs {
        hub.drain(s);
    }
    assert!(
        hub.interest(subs[1]).expect("a set").contains(&waiter),
        "the one who waits is in the still body's Soul's set"
    );
    // The world's own entry, as a waiting sit writes it (`worldd::unstick::in_way`).
    let mut own = worldd::unstick::in_way(
        &sim::forms::InWay {
            waiter,
            intent: id(50),
            by: still,
            thing,
            until: 64_000_000,
            first: true,
            tell: true,
            at: 4_000_000,
            to: Some((floor, Vec3::new(1_250_000, 465_000, -700_000))),
        },
        true,
        true,
    );
    own.envelope.sequence = 3;
    assert_eq!(own.envelope.node, waiter, "written on the one who waits");
    let ev = own.events.as_ref().expect("an event")[0].clone();
    assert_eq!(ev.name.as_str(), WORD);
    assert_eq!(
        ev.fields.get(&3),
        Some(&still.to_value()),
        "3: the still body"
    );
    // #8941: 6 the place the waiter's line runs to, as a refusal's place to stand is written: its floor and the point.
    assert_eq!(
        ev.fields
            .get(&6)
            .and_then(replica::intents::Stand::from_value),
        Some(replica::intents::Stand {
            on: floor,
            at: [1_250_000, 465_000, -700_000],
            again: false,
            carried: false,
        }),
        "6: the place's point on its floor"
    );
    hub.tick(&part(&[own])).expect("the make-way");
    let got = subs.map(|s| {
        hub.drain(s)
            .iter()
            .filter(|o| holds(&o.bytes, WORD))
            .count()
    });
    println!(
        "the world's own make-way: received [by the one who waits, by the still body] {got:?}"
    );
    assert_eq!(got[1], 1, "the still body's Soul receives it, once");
    // A queue head's, written under its order by its own actor (`sim::orders`): the same event and fields 1 to 4.
    let mut queued = effect(
        4,
        waiter,
        Actor::Soul(id(20)),
        Vec::new(),
        Some(vec![Event {
            name: name(sim::orders::MAKE_WAY),
            fields: BTreeMap::from([
                (1, waiter.to_value()),
                (2, id(51).to_value()),
                (3, still.to_value()),
                (4, thing.to_value()),
            ]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
    );
    queued.envelope.cause = Cause::Intent(id(51));
    hub.tick(&part(&[queued]))
        .expect("the queue head's make-way");
    let got = subs.map(|s| {
        hub.drain(s)
            .iter()
            .filter(|o| holds(&o.bytes, WORD))
            .count()
    });
    println!("a queue head's make-way: received {got:?}");
    assert_eq!(
        got[1], 1,
        "the still body's Soul receives the queue head's, once"
    );
}

/// #8853: what the one who waits reads when the body in its way is one it may not see, or that may not see it: the
/// thing and "somebody", no id, and no claim that anybody was told.
#[test]
fn i8853_a_hidden_body_in_the_way_is_somebody() {
    let (thing, by) = (id(9), id(3));
    let named = worldd::unstick::way_waits(thing, Some(by));
    let hidden = worldd::unstick::way_waits(thing, None);
    println!("{named}\n{hidden}");
    let shown = replica::world_model::show(by);
    assert!(named.contains(&shown) && named.contains("is told so"));
    assert!(hidden.contains("somebody stands in the way") && !hidden.contains(&shown));
    assert!(!hidden.contains("told"), "nobody was told: {hidden}");
    assert!(hidden.contains("at most 60 s"));
}
