//! #9515: listeners are served apart. Whatever one of them is sent, every tick is read, and the others hear the world as
//! before.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Purpose, Scope as IdScope};
use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Vec3};
use replica::speech::{Said, heard};
use replica::views::Level;
use replica::world_model::Audience;
use worldd::views::subscription::{Hub, Kind, Out, Request, Scope};

/// A pinned body kind, as a log names it.
const BODY: &str =
    "souls:body@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb2";
const BUDGET: u64 = 8_000;
/// The room a body stands in when none is named, and who speaks.
const ROOM: u64 = 1;
const SPEAKER: u64 = 2;

fn id(n: u64) -> Id {
    Id::new(IdScope([0x95; 16]), n).expect("an id")
}

fn effect(second: u64, node: u64, changes: Vec<Change>) -> Effect {
    let change = |change| ChangeRec {
        change,
        rest: Rest::new(),
    };
    Effect {
        envelope: Envelope {
            sequence: 1,
            at: i64::try_from(second).expect("a second") * 1_000_000,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: id(node),
        },
        body: Body::Changes(changes.into_iter().map(change).collect()),
        events: None,
        rest: Rest::new(),
    }
}

fn pose(room: u64) -> Pose {
    Pose {
        frame: Frame {
            node: id(room),
            slot: None,
        },
        position: Vec3::new(0, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: id(room),
            height: 0,
        },
    }
}

/// `body` comes to stand in `room`.
fn stands(second: u64, body: u64, room: u64) -> Effect {
    let create = Change::Create {
        node: id(body),
        kind: Name::new(BODY).expect("a name"),
        pose: pose(room),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    effect(second, room, vec![create])
}

/// `body` walks, in `room`.
fn walks(second: u64, body: u64, room: u64) -> Effect {
    let motion = Change::Motion(HandOff {
        node: id(body),
        at: i64::try_from(second).expect("a second") * 1_000_000,
        from: Owner::Mover,
        to: Owner::Mover,
        pose: pose(room),
        linear: Vec3::new(1_000_000, 0, 0),
        angular: Vec3::ZERO,
    });
    effect(second, body, vec![motion])
}

/// Line `sequence`, said to `body` alone.
fn line(second: u64, sequence: u64, body: u64) -> Effect {
    let audience = Audience::Of(id(body));
    let said = Said {
        words: id(90),
        reach_mm: 1_000,
        audience,
        hearers: BTreeSet::from([id(body)]),
        length: 500_000,
    };
    let mut e = effect(second, SPEAKER, Vec::new());
    e.envelope.sequence = sequence;
    e.envelope.audience = audience;
    e.events = Some(vec![said.event()]);
    e
}

/// One tick of the world. That it is read is what these tests are about.
fn tick(hub: &mut Hub, effects: &[Effect]) {
    let lineage = Hash::of(Purpose::Fixture, b"9515-listeners-apart");
    let effects = effects.iter().map(Effect::to_value).collect();
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes(lineage.to_bytes())),
        (2, Value::Array(effects)),
    ]));
    let part = Part::read(&encode(&part).expect("bytes")).expect("a part");
    assert!(hub.tick(&part).is_ok(), "a tick was not read");
}

/// A hub in whose room each of `bodies` stands from second 10 on.
fn room(bodies: impl IntoIterator<Item = u64>) -> Hub {
    let mut hub = Hub::new();
    let stand: Vec<Effect> = bodies.into_iter().map(|b| stands(10, b, ROOM)).collect();
    tick(&mut hub, &stand);
    hub
}

fn listens(hub: &mut Hub, body: u64, level: Level, budget: u64) -> usize {
    let r = Request {
        scopes: vec![Scope::Follow(id(body))],
        level,
        budget,
    };
    hub.subscribe_as(r, BTreeSet::from([id(body)]))
        .expect("subscribed")
}

/// The sequences of the lines among `items`, in the order sent.
fn lines(items: &[Out]) -> Vec<u64> {
    let of = |o: &Out| heard(&o.bytes).expect("an item").map(|h| h.sequence);
    items.iter().filter_map(of).collect()
}

fn counts(items: &[Out]) -> usize {
    items.iter().filter(|o| o.kind == Kind::Count).count()
}

fn bytes(items: &[Out]) -> u64 {
    items.iter().map(|o| o.bytes.len() as u64).sum()
}

/// The bytes of one line and of one count, as a listener is sent them.
fn sizes() -> (u64, u64) {
    let mut hub = room([3]);
    let s = listens(&mut hub, 3, Level::Counts, BUDGET);
    hub.drain(s);
    tick(&mut hub, &[line(11, 1_000, 3)]);
    let sent = hub.drain(s);
    let size = |kind| {
        let mut of = sent.iter().filter(|o| o.kind == kind);
        let one = of.next().expect("one of the kind").bytes.len() as u64;
        assert!(of.next().is_none(), "one alone");
        one
    };
    let (line, count) = (size(Kind::Addressed), size(Kind::Count));
    println!("a line {line} bytes, a count {count} bytes");
    (line, count)
}

/// Two who listen in one room are each sent their own lines once and in order, and their counts; and each has the level it
/// asked for in the end.
#[test]
fn i9515_two_listeners_are_each_sent_their_own() {
    const LINES: u64 = 4;
    let (line_bytes, count) = sizes();
    for level in [Level::Counts, Level::Full] {
        for budget in LINES * line_bytes - 1..=LINES * line_bytes + count + 1 {
            let mut hub = room([3, 4]);
            let one = listens(&mut hub, 3, level, budget);
            let other = listens(&mut hub, 4, Level::Counts, BUDGET);
            hub.drain(one);
            hub.drain(other);
            let (mut got, mut others, mut others_counts) = (Vec::new(), Vec::new(), 0);
            let mut last = Vec::new();
            for second in 11..40 {
                let mut said = vec![line(second, 1_000 + second, 4)];
                if [14, 15].contains(&second) {
                    let of = |n| line(second, 2_000 + second * 10 + n, 3);
                    said.extend((0..LINES).map(of));
                }
                tick(&mut hub, &said);
                last = hub.drain(one);
                assert!(bytes(&last) <= budget, "over its budget at {second}");
                got.extend(lines(&last));
                let sent = hub.drain(other);
                others.extend(lines(&sent));
                others_counts += counts(&sent);
            }
            let said = |second: u64| (0..LINES).map(move |n| 2_000 + second * 10 + n);
            let all: Vec<u64> = said(14).chain(said(15)).collect();
            assert_eq!(got, all, "each line once, in order: budget {budget}");
            assert_eq!(others, (1_011..1_040).collect::<Vec<u64>>());
            assert_eq!(others_counts, 29, "the other is sent its counts");
            let granted = hub.granted(one).expect("a grant").level;
            assert_eq!(granted, level, "the level it asked for: budget {budget}");
            if level == Level::Counts {
                assert_eq!(counts(&last), 1, "its counts come: budget {budget}");
            }
        }
    }
}

/// Of ten listeners one is told much for a long while: the nine others are sent, byte for byte, what they are sent in the
/// same world with nothing said to that one.
#[test]
fn i9515_nine_listeners_hear_the_same_whatever_a_tenth_is_told() {
    const LOUD: u64 = 20;
    let (one, _) = sizes();
    for budget in (10 * one..11 * one).step_by(7) {
        let run = |loud: bool| {
            let mut hub = room(3..13);
            let subs: Vec<usize> = (3..13)
                .map(|b| listens(&mut hub, b, Level::Counts, budget))
                .collect();
            let mut sent: Vec<Vec<Out>> = vec![Vec::new(); subs.len()];
            for second in 11..60 {
                let mut said: Vec<Effect> = (4..13)
                    .map(|b| line(second, 1_000 + second * 20 + b, b))
                    .collect();
                if loud && second < 30 {
                    let of = |n| line(second, 10_000 + second * LOUD + n, 3);
                    said.extend((0..LOUD).map(of));
                }
                tick(&mut hub, &said);
                for (all, s) in sent.iter_mut().zip(&subs) {
                    all.extend(hub.drain(*s));
                }
            }
            sent
        };
        let (with, without) = (run(true), run(false));
        let to_it = lines(&with[0]);
        assert_eq!(to_it.len(), 19 * 20, "all that was said to it");
        assert!(to_it.is_sorted(), "in order");
        for (n, (with, without)) in with.iter().zip(&without).enumerate().skip(1) {
            let same = with.iter().map(|o| &o.bytes);
            assert!(
                same.eq(without.iter().map(|o| &o.bytes)),
                "listener {n} of the others, budget {budget}"
            );
        }
    }
}

/// The same after a restart: a hub that has just read its log again sends one listener all it missed, second after
/// second, while another listens.
#[test]
fn i9515_what_one_is_sent_again_changes_nothing_for_another() {
    let (one, _) = sizes();
    for budget in (10 * one..11 * one).step_by(7) {
        let mut hub = room([3, 4]);
        for second in 11..31 {
            let of = |n| line(second, 1_000 + second * 20 + n, 3);
            let said: Vec<Effect> = (0..15).map(of).collect();
            tick(&mut hub, &said);
        }
        let other = listens(&mut hub, 4, Level::Counts, BUDGET);
        hub.drain(other);
        let away = listens(&mut hub, 3, Level::Counts, budget);
        hub.again(away, 11).expect("asked");
        let mut got = hub.drain(away);
        let (mut others, mut others_counts) = (Vec::new(), 0);
        for second in 31..80 {
            tick(&mut hub, &[line(second, 10_000 + second, 4)]);
            let sent = hub.drain(away);
            assert!(bytes(&sent) <= budget, "over its budget at {second}");
            got.extend(sent);
            let sent = hub.drain(other);
            others.extend(lines(&sent));
            others_counts += counts(&sent);
        }
        let missed = lines(&got);
        assert_eq!(missed.len(), 20 * 15, "all it missed: budget {budget}");
        assert!(missed.is_sorted(), "in order");
        let end = got.iter().position(|o| o.kind == Kind::Again);
        let end = end.expect("it is told where that ends");
        let Value::Map(mark) = decode(&got[end].bytes).expect("an item").value else {
            panic!("a map");
        };
        assert_eq!(mark[&3], Value::Uint(1), "that was all");
        assert!(lines(&got[end..]).is_empty(), "nothing it missed is after");
        assert_eq!(counts(&got[..end]), 0, "no counts before that");
        assert!(counts(&got[end..]) > 0, "its counts after that");
        assert_eq!(others, (10_031..10_080).collect::<Vec<u64>>());
        assert_eq!(others_counts, 49, "the other is sent its counts");
    }
}

/// One who follows ten bodies in five rooms, twenty ticks a second: it is told each room once, and again only when one
/// of them changes it; it is sent each room's count once a second, and each line said to one of them at once.
#[test]
fn i9515_who_follows_several_bodies_is_told_each_ones_room_once() {
    let mut hub = Hub::new();
    // At 20 one of the two in a room goes to another's; at 30 the other follows it.
    let room = |second: u64, body: u64| match body {
        100 if second >= 20 => 2,
        105 if second >= 30 => 2,
        _ => 1 + body % 5,
    };
    let stand: Vec<Effect> = (100..110).map(|b| stands(10, b, room(10, b))).collect();
    tick(&mut hub, &stand);
    let r = Request {
        scopes: (100..110).map(|b| Scope::Follow(id(b))).collect(),
        level: Level::Counts,
        budget: BUDGET,
    };
    let page = hub.subscribe_as(r, BTreeSet::new()).expect("subscribed");
    let mut told = hub.drain(page);
    let of = |items: &[Out], kind| items.iter().filter(|o| o.kind == kind).count();
    for second in 11..40 {
        let mut sent = Vec::new();
        for n in 0..20 {
            let body = 100 + n % 10;
            let mut said = line(second, 1_000 + second * 20 + n, body);
            said.envelope.audience = Audience::Everyone;
            tick(&mut hub, &[walks(second, body, room(second, body)), said]);
            let now = hub.drain(page);
            assert_eq!(lines(&now), [1_000 + second * 20 + n], "at once");
            sent.extend(now);
        }
        let rooms = if second > 30 { 4 } else { 5 };
        assert!(second == 30 || counts(&sent) == rooms, "at {second}");
        told.extend(sent);
        assert_eq!(of(&told, Kind::Added), 5, "each room once, at {second}");
        let left = usize::from(second >= 30);
        assert_eq!(of(&told, Kind::Dropped), left, "when nobody is in it");
    }
}

/// Who follows two bodies in two rooms is sent what happens near each of them, and told once who is near.
#[test]
fn i9515_who_follows_two_bodies_sees_what_is_near_each() {
    let mut hub = Hub::new();
    let stand = [(100, 1), (101, 1), (200, 5), (201, 5), (300, 6)];
    tick(&mut hub, &stand.map(|(b, room)| stands(10, b, room)));
    let r = Request {
        scopes: vec![Scope::Follow(id(100)), Scope::Follow(id(200))],
        level: Level::Full,
        budget: 1_000_000,
    };
    let page = hub.subscribe_as(r, BTreeSet::new()).expect("subscribed");
    let mut told = hub.drain(page);
    // The first tick finds who is near.
    tick(&mut hub, &[walks(11, 300, 6)]);
    told.extend(hub.drain(page));
    for second in 12..20 {
        for (body, room, near) in [(101, 1, 1), (201, 5, 1), (300, 6, 0)] {
            tick(&mut hub, &[walks(second, body, room)]);
            let sent = hub.drain(page);
            let entries = sent.iter().filter(|o| o.kind == Kind::Entry).count();
            assert_eq!(entries, near, "{body} at {second}");
            told.extend(sent);
        }
    }
    let members = told.iter().filter(|o| o.kind == Kind::Members).count();
    assert_eq!(members, 1, "told once who is near");
    let near = BTreeSet::from([100, 101, 200, 201].map(id));
    assert_eq!(hub.interest(page), Some(&near));
}
