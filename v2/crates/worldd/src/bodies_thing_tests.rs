//! #8513: where a walk that names a thing goes, how far it is told to be and what it may know, on N2's test world:
//! the walking map built from the world as it started, and the world's own tree beside it with what came after.

use super::*;
use replica::rules::json::{self, Value as Json};

const M: i64 = 1_000_000;

fn humanoid() -> Family {
    let leg = |n: &str| replica::bodies::Resource {
        name: Name::new(n).expect("a fixed name"),
        class: Class::Locomotion,
        slot: None,
    };
    Family {
        name: Name::new("souls:humanoid").expect("a fixed name"),
        resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
    }
}

/// The closed container's entry: only the world's creator sees in.
const BOX: &str = r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#;

/// N2's test world with, after its own things: a table, a small thing on the open ground, a box of a closed kind with
/// a small thing in it, and two marks where the bodies stand, each with a small thing. `live` is the world as it is
/// now; without it, the world as the walking map last heard of it: the small thing on the ground somewhere else, and
/// the two the bodies hold still lying on the ground. Both list the same things in the same order, so each has the
/// same id in both.
fn facts(live: bool) -> String {
    facts_with(live, &[])
}

/// [`facts`] with the things and named places `more` after its own, the same in both worlds.
fn facts_with(live: bool, more: &[String]) -> String {
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let kind = |name: &str| {
        json::parse(&format!(
            r#"{{"ref": "core-{name}@1", "hash": "{}", "name": "core:{name}", "form": "point"}}"#,
            replica::encode::to_hex(&replica::ids::sha256(
                format!("souls/testworld/core-{name}@1").as_bytes()
            ))
        ))
        .unwrap()
    };
    let thing = |id: &str, kind: &str, parent: Option<&str>, (x, z): (i64, i64)| {
        let parent = parent.map_or("null".to_owned(), |p| format!(r#""{p}""#));
        let world = if parent == "null" {
            format!(r#""world": [{x}, 0, {z}, 0],"#)
        } else {
            String::new()
        };
        json::parse(&format!(
            r#"{{"id": "{id}", "def": "core-{kind}@1", "ref": "core-{kind}@1", "parent": {parent},
                "pose": [{x}, 0, {z}, 0], {world} "scale_ppm": 1000000, "name": "{id}"}}"#
        ))
        .unwrap()
    };
    let more = more.iter().map(|t| json::parse(t).unwrap());
    let (places, more): (Vec<Json>, Vec<Json>) = more.partition(|t| t.get("of").is_some());
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("places", Json::Arr(a)) => a.extend(places.iter().cloned()),
            ("kinds", Json::Arr(a)) => a.extend(["table", "small", "box", "mark"].map(kind)),
            ("things", Json::Arr(a)) => {
                a.push(thing("table", "table", None, (4_000, 18_000)));
                a.push(thing("moved", "small", None, if live { NOW } else { WAS }));
                a.push(thing("box", "box", None, (-8_000, 31_000)));
                a.push(thing("inside", "small", Some("box"), (0, 0)));
                a.push(thing("walker", "mark", None, (0, 26_000)));
                a.push(thing("holder", "mark", None, (10_000, 20_000)));
                if live {
                    a.push(thing("held", "small", Some("holder"), (0, 0)));
                    a.push(thing("mine", "small", Some("walker"), (0, 0)));
                } else {
                    a.push(thing("held", "small", None, (20_000, 20_000)));
                    a.push(thing("mine", "small", None, (22_000, 20_000)));
                }
                a.extend(more.iter().cloned());
            }
            _ => {}
        }
    }
    f.to_json()
}

/// Where the small thing on the ground was when the walking map last heard of it, and where the world has it, mm.
const WAS: (i64, i64) = (16_000, 31_000);
const NOW: (i64, i64) = (-14_000, 10_000);

/// The bodies on the walking map built from the world as it was, the world as it is now, and its closed kinds.
fn bench() -> (Bodies, import_eden::Import, crate::closed::Closed) {
    bench_with(&[])
}

/// [`bench`] with the things `more` in both worlds.
fn bench_with(more: &[String]) -> (Bodies, import_eden::Import, crate::closed::Closed) {
    bench_at(more, [(0, 26_000), (10_000, 20_000)])
}

/// [`bench_with`], the walker and the holder standing at `at` on the open ground, mm.
fn bench_at(
    more: &[String],
    at: [(i64, i64); 2],
) -> (Bodies, import_eden::Import, crate::closed::Closed) {
    bench_on(more, "ground", at)
}

/// [`bench_with`], the walker and the holder standing at `at` on `floor`, mm in its frame.
fn bench_on(
    more: &[String],
    floor: &str,
    at: [(i64, i64); 2],
) -> (Bodies, import_eden::Import, crate::closed::Closed) {
    let im = import_eden::load(&facts_with(false, more)).expect("the map's world");
    let ground = im.nodes["ground"];
    let root = im.nodes["world"];
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(
                replica::ids::Hash::of(replica::ids::Purpose::Fixture, b"souls/8513/1").to_bytes(),
            ),
        ),
        (2, Value::Bytes(replica::effects::schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(Vec::new())),
        (7, Value::Array(Vec::new())),
    ]));
    let header = replica::effects::Header::read(&replica::encode::encode(&v).unwrap()).unwrap();
    let next = im.tree.to_state().next;
    let names = im.nodes;
    let town = Town::new(
        im.tree,
        ground,
        sim::links::Doors::new(header, im.rules, next),
    )
    .expect("the map");
    let live = import_eden::load(&facts_with(true, more)).expect("the world");
    assert_eq!(live.nodes, names, "each thing has one id in both");
    let floor = live.nodes[floor];
    let placed: Vec<Moved> = ["walker", "holder"]
        .into_iter()
        .zip(at)
        .map(|(name, (x, z))| {
            town.surfaces[&floor]
                .place(
                    live.nodes[name],
                    Frame {
                        node: floor,
                        slot: None,
                    },
                    Vec3::new(x * 1_000, 0, z * 1_000),
                    Quat::IDENTITY,
                )
                .expect("placed")
        })
        .collect();
    let mut bodies = Bodies::new(town, 50_000).expect("the bodies");
    for m in placed {
        bodies.add_body(humanoid(), m).expect("added");
    }
    let closed = crate::closed::Closed::of(&[("eden:box".to_owned(), json::parse(BOX).unwrap())]);
    (bodies, live, closed)
}

fn level(a: Vec3, b: Vec3) -> i64 {
    ((i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt()) as i64
}

/// A thing moved since the walking map last heard of it: a walk to it is sent to where the world has it, and the
/// distance told is the distance to there. With the map's tree alone (as before the fix) it goes to the old place.
#[test]
fn a_thing_moved_since_the_map_heard_of_it_is_walked_to_where_the_world_has_it() {
    let (mut b, live, closed) = bench();
    let (walker, moved, ground) = (
        live.nodes["walker"],
        live.nodes["moved"],
        live.nodes["ground"],
    );
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let (was, now) = (
        Vec3::new(WAS.0 * 1_000, 0, WAS.1 * 1_000),
        Vec3::new(NOW.0 * 1_000, 0, NOW.1 * 1_000),
    );
    let old = b.goal(None, walker, moved, None).expect("the map's goal");
    assert!(level(old.point(), was) < 1_000, "the map alone: {old:?}");
    let to = b.goal(Some(&world), walker, moved, None).expect("a goal");
    assert!(
        to.node == ground && level(to.point(), now) < 1_000,
        "{to:?}"
    );
    assert_eq!(
        b.thing_spot(Some(&world), walker, moved),
        Some((ground, to.point()))
    );
    let far = level(Vec3::new(0, 0, 26 * M), now) / 1000;
    assert_eq!(
        b.gap_of(Some(&world), moved, walker),
        u64::try_from(far).ok()
    );
    assert_ne!(b.gap_of(None, moved, walker), u64::try_from(far).ok());
}

/// A thing made after the walking map was built is in the world's tree only: a walk to it is sent to where it is, it
/// is there for the check a client runs, and the distance told is the distance to it. With the map's tree alone (as
/// before the fix) the walk is refused: the map has no such node.
#[test]
fn a_thing_made_after_the_map_was_built_is_walked_to_where_the_world_has_it() {
    use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
    let (mut b, live, closed) = bench();
    let (walker, ground, root) = (
        live.nodes["walker"],
        live.nodes["ground"],
        live.nodes["world"],
    );
    let like = live
        .tree
        .node(live.tree.handle(live.nodes["moved"]).unwrap())
        .unwrap();
    let (kind, fields) = (like.kind().clone(), like.fields().clone());
    let header = import_eden::header(root, &live.rules).unwrap();
    let version = live.tree.next();
    let mut now = replica::apply::Replica::restored(header, live.tree, version);
    let made = Id::new(Scope([0x96; 16]), 999).unwrap();
    assert!(b.town.tree.handle(made).is_none() && now.tree().handle(made).is_none());
    let at = Vec3::new(-20 * M, 0, 4 * M);
    let effect = Effect {
        envelope: Envelope {
            sequence: now.version(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: ground,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Create {
                node: made,
                kind,
                pose: Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position: at,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                },
                audience: Audience::Everyone,
                fields,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    sim::commit::write(&mut now, &[effect]).expect("made");
    let world = World {
        tree: now.tree(),
        closed: &closed,
    };
    let ask = Ask::Walk {
        node: made,
        point: None,
        gait: None,
    };
    let refused = b.goal(None, walker, made, None).unwrap_err();
    assert_eq!(refused.name, "node-missing", "the map alone: {refused:?}");
    assert!(!b.seen(None, walker, &ask).has);
    let to = b.goal(Some(&world), walker, made, None).expect("a goal");
    assert!(to.node == ground && level(to.point(), at) < 1_000, "{to:?}");
    assert!(b.seen(Some(&world), walker, &ask).has);
    assert_eq!(
        b.thing_spot(Some(&world), walker, made),
        Some((ground, to.point()))
    );
    let far = level(Vec3::new(0, 0, 26 * M), at) / 1000;
    assert_eq!(
        b.gap_of(Some(&world), made, walker),
        u64::try_from(far).ok()
    );
}

/// A thing in a closed container is, for a walk, a node that is not there: the same name and words as an id the
/// world never had, no place, no distance, and not there for the check a client runs. The container is walked to.
#[test]
fn a_thing_in_a_closed_container_is_never_placed_told_or_named_by_a_walk() {
    let (mut b, live, closed) = bench();
    let (walker, inside, boxed) = (
        live.nodes["walker"],
        live.nodes["inside"],
        live.nodes["box"],
    );
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let never = Id::new(walker.scope(), 4_000_000_000).unwrap();
    assert!(live.tree.handle(never).is_none());
    let hidden = b.goal(Some(&world), walker, inside, None).unwrap_err();
    let unknown = b.goal(Some(&world), walker, never, None).unwrap_err();
    assert_eq!(hidden.name, unknown.name);
    assert_eq!(hidden.detail, replica::world_model::show(inside));
    assert_eq!(unknown.detail, replica::world_model::show(never));
    assert!(!hidden.detail.contains(&replica::world_model::show(boxed)));
    assert_eq!(b.thing_spot(Some(&world), walker, inside), None);
    assert_eq!(b.gap_of(Some(&world), inside, walker), None);
    let ask = Ask::Walk {
        node: inside,
        point: None,
        gait: None,
    };
    assert!(!b.seen(Some(&world), walker, &ask).has);
    // A fallback after it is taken, and nothing of the hidden thing is in what the bind answers.
    let asked = Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask,
        fallbacks: vec![Ask::Walk {
            node: boxed,
            point: None,
            gait: None,
        }],
    };
    assert_eq!(
        b.bind(Some(&world), &asked).map(|(rank, _)| rank).ok(),
        Some(1)
    );
    let to = b
        .goal(Some(&world), walker, boxed, None)
        .expect("the container is walked to");
    assert!(
        level(to.point(), Vec3::new(-8 * M, 0, 31 * M)) < 1_000,
        "{to:?}"
    );
}

/// #3915: a thing shown to one Soul alone is walked to by that Soul; to any other it is not there, as one that never was
/// is not, and in the same words. What goes to everyone names only what everyone may see: a walk, a move, and where a
/// body sits or lies.
#[test]
fn a_walk_names_what_its_soul_may_see_and_what_goes_to_everyone_what_everyone_may() {
    use crate::unstick::{place_shown, thing_shown};
    use replica::effects::{Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
    use replica::world_model::Audience;
    let (mut b, mut live, closed) = bench();
    let names = ["walker", "holder", "ground", "table", "world"].map(|n| live.nodes[n]);
    let [walker, holder, ground, table, root] = names;
    let header = import_eden::header(root, &live.rules).unwrap();
    let kind = {
        let n = live.tree.node(live.tree.handle(table).unwrap()).unwrap();
        n.kind().clone()
    };
    let (its, never) = (
        Id::new(walker.scope(), 4_000_000_001).unwrap(),
        Id::new(walker.scope(), 4_000_000_000).unwrap(),
    );
    let audience = Audience::Of(walker);
    let made = Effect {
        envelope: Envelope {
            sequence: live.tree.to_state().next,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node: ground,
        },
        body: replica::effects::Body::Changes(vec![ChangeRec {
            change: Change::Create {
                node: its,
                kind,
                pose: replica::pose::Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: replica::pose::Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                },
                audience,
                fields: BTreeMap::new(),
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(vec![made.to_value()])),
    ]));
    let part = Part::read(&replica::encode::encode(&part).unwrap()).unwrap();
    live.tree.apply(&header, &part).expect("the thing made");
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    for (thing, who, there) in [
        (its, walker, true),
        (its, holder, false),
        (never, holder, false),
        (table, holder, true),
    ] {
        let walk = Ask::Walk {
            node: thing,
            point: None,
            gait: None,
        };
        let rests = there && thing != its;
        let asks = [
            (walk, there),
            (Ask::Sit { thing }, rests),
            (Ask::Lie { thing }, rests),
        ];
        for (ask, may) in asks {
            let has = b.seen(Some(&world), who, &ask).has;
            assert_eq!(has, may, "{ask:?} by {}", replica::world_model::show(who));
        }
    }
    // Sitting and lying there directly follow the same rule.
    let god = Actor::Creator(root);
    for (thing, who, actor, name) in [
        (its, holder, Actor::Soul(holder), "thing-missing"),
        (never, holder, Actor::Soul(holder), "thing-missing"),
        (never, holder, god, "thing-missing"),
        (its, holder, god, "place-out-of-sight"),
        (its, walker, Actor::Soul(walker), "place-out-of-sight"),
    ] {
        for ask in [Ask::Sit { thing }, Ask::Lie { thing }] {
            let asked = Asked {
                body: who,
                actor,
                ask,
                fallbacks: Vec::new(),
            };
            let mut started = b.start_with(Some(&world), vec![(never, asked)], true);
            let r = started.remove(0).1.expect_err("nobody sits there");
            assert_eq!(r.name, name, "{}", r.detail);
            if name == "thing-missing" {
                assert_eq!(r.detail, crate::acts::gone_words(thing));
            }
        }
    }
    // So does a ranked list of them.
    b.add_place(place_at(its, ground, (0, 600)))
        .expect("a place");
    b.add_place(place_at(table, ground, (4_000, 18_600)))
        .expect("a place");
    let listed = |b: &mut Bodies, [first, then]: [Id; 2]| {
        let asked = Asked {
            body: holder,
            actor: Actor::Soul(holder),
            ask: Ask::Sit { thing: first },
            fallbacks: vec![Ask::Sit { thing: then }],
        };
        b.bind(Some(&world), &asked)
    };
    assert_eq!(
        listed(&mut b, [its, table]).expect("the second"),
        (1, Ask::Sit { thing: table })
    );
    assert!(b.slots.set_ground(its, 1, false));
    let other = Id::new(walker.scope(), 4_000_000_002).unwrap();
    let [one, two] = [its, other].map(|then| {
        let r = listed(&mut b, [never, then]).expect_err("nobody sits there");
        (r.name, r.detail)
    });
    assert_eq!(one, two);
    for (thing, named) in [(its, false), (table, true)] {
        b.took.insert(never, (0, Some(thing)));
        b.away_of.insert(never, (thing, 700));
        let took = b.took_public(&live.tree, never);
        assert_eq!(took, Some((0, named.then_some(thing))));
        let away = b.away_public(&live.tree, never);
        assert_eq!(away, named.then_some(700));
        // An order's entries, and those that ask somebody to make way.
        assert_eq!(thing_shown(&closed, &live.tree, thing), named);
        for (floor, open) in [(ground, true), (its, false)] {
            let place = place_shown(&closed, &live.tree, thing, Some((floor, Vec3::ZERO)));
            assert_eq!(place, named && open);
        }
    }
    let [kept, unknown] = [its, never].map(|n| b.goal(Some(&world), holder, n, None).unwrap_err());
    assert_eq!(kept.name, unknown.name);
    assert_eq!(kept.detail, replica::world_model::show(its));
    assert_eq!(unknown.detail, replica::world_model::show(never));
    assert_eq!(b.thing_spot(Some(&world), holder, its), None);
    assert_eq!(b.gap_of(Some(&world), its, holder), None);
    assert!(b.gap_of(Some(&world), its, walker).is_some());
}

/// #3915: a body that hides in a closed container still knows what it holds itself; to anybody else both are not there.
#[test]
fn a_body_in_a_closed_container_walks_to_what_it_holds_and_nobody_else_does() {
    use replica::effects::{Body, TransferRec};
    let (_, live, closed) = bench();
    let n = |name: &str| live.nodes[name];
    let (walker, holder, mine, boxed) = (n("walker"), n("holder"), n("mine"), n("box"));
    let transfer = Id::new(Scope([0x88; 16]), 14).unwrap();
    let now = after(live, |header| {
        let leave = TransferRec::Leave {
            transfer,
            node: walker,
            lineage: header.lineage,
            zone: header.zone,
            pose: Pose {
                frame: Frame {
                    node: boxed,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: boxed,
                    height: 0,
                },
            },
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        vec![
            (walker, Body::Transfer(leave)),
            (boxed, Body::Transfer(arrive)),
        ]
    });
    let world = World {
        tree: now.tree(),
        closed: &closed,
    };
    for (who, there) in [(walker, true), (holder, false)] {
        for thing in [walker, mine] {
            assert_eq!(!world.hides(thing, who), there);
        }
    }
}

/// A thing in a hand is walked to as the body that holds it is, and is as far as that body; in the walker's own
/// hand it is where the walker stands.
#[test]
fn a_thing_in_a_hand_is_walked_to_as_its_holder_is() {
    let (mut b, live, closed) = bench();
    let n = |name: &str| live.nodes[name];
    let (walker, holder, held, mine) = (n("walker"), n("holder"), n("held"), n("mine"));
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let to_holder = b
        .goal(Some(&world), walker, holder, None)
        .expect("to a body");
    assert_eq!(
        b.goal(Some(&world), walker, held, None).ok(),
        Some(to_holder)
    );
    assert_eq!(b.thing_spot(Some(&world), walker, held), b.pose(holder));
    assert_eq!(
        b.gap_of(Some(&world), held, walker),
        b.gap_of(Some(&world), holder, walker)
    );
    let here = b.pose(walker).map(|(frame, at)| Target::new(frame, at));
    assert_eq!(b.goal(Some(&world), walker, mine, None).ok(), here);
    assert_eq!(b.gap_of(Some(&world), mine, walker), Some(0));
}

/// A walk to a body, to a thing the map has where the world has it, and to a named place is sent where it was
/// before: the same goal with the world beside the map as with the map alone.
#[test]
fn a_walk_to_a_body_a_thing_at_rest_or_a_place_is_sent_where_it_was_before() {
    let (mut b, live, closed) = bench();
    let n = |name: &str| live.nodes[name];
    let walker = n("walker");
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    for to in [n("holder"), n("table"), n("square")] {
        let before = b.goal(None, walker, to, None);
        assert!(before.is_ok(), "{before:?}");
        assert_eq!(b.goal(Some(&world), walker, to, None).ok(), before.ok());
        assert_eq!(
            b.gap_of(Some(&world), to, walker),
            b.gap_of(None, to, walker)
        );
    }
    assert_eq!(
        b.thing_spot(Some(&world), walker, n("holder")),
        None,
        "a body is not re-aimed"
    );
    assert_eq!(
        b.thing_spot(Some(&world), walker, n("square")),
        None,
        "a place is not re-aimed"
    );
}

/// The world `live` after `entries`, each by the node whose entry it is.
fn after(
    live: import_eden::Import,
    entries: impl FnOnce(&replica::effects::Header) -> Vec<(Id, replica::effects::Body)>,
) -> replica::apply::Replica {
    use replica::effects::{Cause, Effect, Envelope, Rest};
    let header = import_eden::header(live.nodes["world"], &live.rules).unwrap();
    let entries = entries(&header);
    let version = live.tree.next();
    let mut now = replica::apply::Replica::restored(header, live.tree, version);
    let effects: Vec<Effect> = (now.version()..)
        .zip(entries)
        .map(|(sequence, (node, body))| Effect {
            envelope: Envelope {
                sequence,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        })
        .collect();
    sim::commit::write(&mut now, &effects).expect("written");
    now
}

/// The entries that put `thing` into `into`, as one move.
fn put_into(
    header: &replica::effects::Header,
    thing: Id,
    into: Id,
) -> Vec<(Id, replica::effects::Body)> {
    use replica::effects::{Body, TransferRec};
    let transfer = Id::new(Scope([0x88; 16]), 13).unwrap();
    let leave = TransferRec::Leave {
        transfer,
        node: thing,
        lineage: header.lineage,
        zone: header.zone,
        pose: Pose {
            frame: Frame {
                node: into,
                slot: None,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: into,
                height: 0,
            },
        },
    };
    let arrive = TransferRec::Arrive {
        transfer,
        carried: Vec::new(),
    };
    vec![
        (thing, Body::Transfer(leave)),
        (into, Body::Transfer(arrive)),
    ]
}

/// Steps `b` beside `world` until a move ends: each ended move and how. `None` after `ticks`.
fn until_ended(b: &mut Bodies, world: &Tree, ticks: i64) -> Option<(Id, Result<(), String>)> {
    for _ in 0..ticks {
        let now = b.runner.now + 50_000;
        let ended = b.step_jointly_in(world, now, &mut sim::controller::Alone);
        if let Some(e) = ended.into_iter().next() {
            return Some(e);
        }
    }
    None
}

/// #8812: the thing a walk goes to is put into a closed container in the middle of the walk. The walk ends
/// `node-missing`, as a walk to a node that is not there is refused, with no distance told and no turn toward the
/// container (it faces the way it went); the same walk with the thing left where it was ends done, with a distance.
#[test]
fn a_thing_put_into_a_closed_container_in_the_middle_of_a_walk_ends_it_without_a_word_of_where() {
    let facing = |b: &Bodies, who: Id| b.runner.controller.body(who).unwrap().pose.orientation;
    for hidden in [false, true] {
        let (mut b, live, closed) = bench();
        b.closed = Arc::new(closed);
        let n = |name: &str| live.nodes[name];
        let (walker, moved, boxed) = (n("walker"), n("moved"), n("box"));
        let before = import_eden::load(&facts(true)).unwrap().tree;
        let now = after(live, |header| put_into(header, moved, boxed));
        let id = Id::new(Scope([0x88; 16]), 12).unwrap();
        let asked = Asked {
            body: walker,
            actor: Actor::Soul(walker),
            ask: Ask::Walk {
                node: moved,
                point: None,
                gait: None,
            },
            fallbacks: Vec::new(),
        };
        let started = b.start_committed_in(&before, vec![(id, asked)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        // Two seconds on its way, then the thing is put away (or not).
        assert_eq!(until_ended(&mut b, &before, 40), None, "still on its way");
        let world = if hidden { now.tree() } else { &before };
        let at = |b: &Bodies| b.runner.controller.body(walker).unwrap().pose.position;
        let (mut way, mut last) = (None, None);
        for _ in 0..2_000 {
            let was = at(&b);
            last = until_ended(&mut b, world, 1);
            let d = [at(&b).x - was.x, at(&b).z - was.z];
            way = if d == [0, 0] { way } else { Some(d) };
            if last.is_some() {
                break;
            }
        }
        let (ended, how) = last.expect("the walk ends");
        println!(
            "hidden {hidden}: {how:?}, told {:?}, {:?}",
            b.away_of.get(&id),
            b.no_spot.get(&id)
        );
        assert_eq!(ended, id);
        if !hidden {
            assert_eq!(how, Ok(()));
            assert!(b.away_of.contains_key(&id), "a distance is told");
            continue;
        }
        assert_eq!(how, Err("node-missing".to_owned()));
        assert!(!b.away_of.contains_key(&id), "no distance");
        assert!(!b.thing_moved.contains_key(&id) && !b.stopped_short.contains_key(&id));
        let said = b.no_spot.get(&id).expect("its words").clone();
        assert_eq!(
            (said.name, said.detail),
            ("node-missing", replica::world_model::show(moved))
        );
        // It stops facing the way of its last step, not the container, and nothing turns it after that.
        let way = sim::activity::carry::yaw_toward(way.expect("it walked")).unwrap();
        assert_eq!(until_ended(&mut b, world, 2), None);
        for _ in 0..40 {
            assert_eq!(facing(&b, walker), way);
            assert_eq!(until_ended(&mut b, world, 1), None);
        }
    }
}

/// #9242: a thing that is being put up is moved while somebody walks to it to look. Their walk, which was sent to end
/// beside it, ends as far beside it where it is now, and not in the middle of it.
#[test]
fn i9242_a_walk_that_ends_beside_a_thing_ends_beside_it_where_it_has_been_moved_to() {
    let (mut b, live, closed) = bench();
    b.closed = Arc::new(closed);
    let n = |name: &str| live.nodes[name];
    let (walker, moved, ground) = (n("walker"), n("moved"), n("ground"));
    let before = import_eden::load(&facts(false)).unwrap().tree;
    let beside = |(x, z): (i64, i64)| Vec3::new((x + 3_000) * 1_000, 0, z * 1_000);
    let id = Id::new(Scope([0x92; 16]), 42).unwrap();
    let asked = Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node: moved,
            point: None,
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    b.walks_end_beside(BTreeMap::from([(id, (moved, (ground, beside(WAS))))]));
    let started = b.start_committed_in(&before, vec![(id, asked)]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    assert_eq!(until_ended(&mut b, &before, 40), None, "still on its way");
    let ended = until_ended(&mut b, &live.tree, 4_000).expect("the walk ends");
    assert_eq!(ended, (id, Ok(())));
    let stood = b.runner.controller.body(walker).unwrap().pose.position;
    let off = level(stood, beside(NOW));
    assert!(
        off <= 400_000,
        "{off} µm from where it was to end: {stood:?}"
    );
}

/// A place of `thing` on `floor`, `at` in mm: a chair's, stood at 300 mm before it.
fn place_at(thing: Id, floor: Id, at: (i64, i64)) -> PlaceAt {
    PlaceAt {
        thing,
        place: replica::moves::Place {
            slot: 1,
            height: 450_000,
            stand: [0, 300_000],
        },
        point: Vec3::new(at.0 * 1_000, 450_000, at.1 * 1_000),
        facing: Quat::IDENTITY,
        floor,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    }
}

/// #10586: a seat whose only landing is a board with room for one (a boat's at its steps), and another body standing
/// on it: the rise is answered with who keeps it there and what to do next, a body its Soul may not be told of as
/// "somebody". Once that one is gone, asked again, it stands on the board.
#[test]
fn a_rise_kept_by_another_body_is_answered_with_who_and_what_to_do() {
    for hidden in [false, true] {
        // The holder stands 100 mm past the seat's stand point.
        let (mut b, live, closed) = bench();
        b.closed = Arc::new(closed);
        let n = |name: &str| live.nodes[name];
        let (walker, holder, moved) = (n("walker"), n("holder"), n("moved"));
        let (boxed, ground) = (n("box"), n("ground"));
        b.add_place(place_at(moved, ground, (10_000, 19_600)))
            .expect("its place");
        let seated = Pose {
            frame: Frame {
                node: moved,
                slot: None,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        let now = b.runner.now;
        let seated = Placed::from([(walker, (seated, Some(Stance::Sit)))]);
        let refused = b.seat_placed(&seated, &HeldFrom::default(), now);
        assert!(refused.is_empty(), "{refused:?}");
        // The board: 400 mm square, the holder in the middle of it.
        let y = b.pose(holder).expect("the holder").1.y / 1_000;
        let y = i32::try_from(y).expect("a height");
        let corners = vec![
            [9_800, y, 19_800],
            [10_200, y, 19_800],
            [10_200, y, 20_200],
            [9_800, y, 20_200],
        ];
        let board = sim::ground::Piece {
            outline: vec![corners.clone()],
            vertices: corners,
            triangles: vec![[0, 2, 1], [0, 3, 2]],
            ground: sim::gaits::Ground::Dry,
        };
        let board = sim::mover::Surface::new(ground, vec![board]);
        b.town.surfaces.insert(ground, board);
        let world = after(live, |header| match hidden {
            true => put_into(header, holder, boxed),
            false => Vec::new(),
        });
        // A rise, asked and stepped until it ends: how, and its words.
        let rise = |b: &mut Bodies, k: u64| {
            let id = Id::new(Scope([0x88; 16]), k).unwrap();
            let asked = Asked {
                body: walker,
                actor: Actor::Soul(walker),
                ask: Ask::Rise,
                fallbacks: Vec::new(),
            };
            let mut asked = vec![(id, asked)];
            for _ in 0..2_000 {
                let said = b.start_committed_in(world.tree(), std::mem::take(&mut asked));
                assert!(said.iter().all(|(_, r)| r.is_ok()), "{said:?}");
                if let Some((ended, how)) = until_ended(b, world.tree(), 1) {
                    assert_eq!(ended, id);
                    return (how, b.no_spot.remove(&id));
                }
            }
            panic!("the rise never ended")
        };
        let (how, said) = rise(&mut b, 18);
        let who = match hidden {
            true => "somebody".to_owned(),
            false => replica::world_model::show(holder),
        };
        println!("hidden {hidden}: {how:?}, {said:?}");
        assert_eq!(how, Err("off-surface".to_owned()));
        let said = said.expect("its words");
        assert_eq!(said.name, "off-surface");
        let words = format!(
            "{}: {who} stands where it would rise, and no floor within 3000000 µm of the slot by a way out; next: ask \
             again once they step aside",
            replica::world_model::show(moved)
        );
        assert_eq!(said.detail, words);
        assert_eq!(b.slots.held_by(walker), Some(moved), "seated still");
        assert!(b.runner.controller.remove(holder), "gone");
        assert_eq!(rise(&mut b, 19), (Ok(()), None));
        assert_eq!(b.slots.held_by(walker), None, "it stands");
    }
}

/// `body`'s queue to sit on `thing`.
fn queue_for(body: Id, thing: Id) -> Intent {
    Intent {
        actor: Actor::Soul(body),
        verb: Name::new("souls:queue").unwrap(),
        target: Some(replica::intents::Target::Node(thing)),
        parameters: BTreeMap::from([(1, Value::Text(Name::new("eden:sit").unwrap()))]),
        sequence: 1,
        basis: Value::Array(vec![
            Value::Bytes(vec![0; 16]),
            body.to_value(),
            Value::Uint(0),
            Value::Uint(0),
        ]),
        expiry: 180_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: Some(body),
        reflex: false,
    }
}

/// #3915: a queue for a place ends by the same rule as sitting there directly.
#[test]
fn a_queue_ends_by_the_same_rule_as_sitting_there_directly() {
    for put_away in [true, false] {
        let (mut b, live, closed) = bench();
        b.closed = Arc::new(closed);
        let n = |name: &str| live.nodes[name];
        let (walker, moved, boxed, ground) = (n("walker"), n("moved"), n("box"), n("ground"));
        let at = (NOW.0, NOW.1 + 600);
        b.add_place(place_at(moved, ground, at)).expect("its place");
        let before = import_eden::load(&facts(true)).unwrap().tree;
        let after = after(live, |header| put_into(header, moved, boxed));
        let queue = queue_for(walker, moved);
        let id = Id::new(Scope([0x88; 16]), 14).unwrap();
        let now = b.runner.now;
        crate::orders::accept_in(&mut b, &before, &queue, walker, id, now, false).expect("queued");
        assert_eq!(until_ended(&mut b, &before, 20), None, "on its way");
        assert!(b.orders.open(walker).is_some(), "it waits");
        let from = b.orders.log.len();
        assert!(b.slots.set_ground(moved, 1, false));
        let world = if put_away { after.tree() } else { &before };
        assert_eq!(until_ended(&mut b, world, 1), None);
        let ends: Vec<(&str, Audience)> = b.orders.log[from..]
            .iter()
            .flat_map(|e| {
                let told = e.events.iter().flatten();
                told.filter_map(sim::orders::end_reason)
                    .map(|r| (r, e.envelope.audience))
            })
            .collect();
        println!("put away {put_away}: {ends:?}");
        let end = match put_away {
            true => (sim::orders::TARGET_GONE, Audience::Of(walker)),
            false => ("souls:place-no-ground", Audience::Everyone),
        };
        assert_eq!(ends, vec![end]);
        let public = |e: &&Effect| e.envelope.audience == Audience::Everyone;
        let told = b.orders.log[from..].iter().filter(public).count();
        assert!(!put_away || told == 0, "{told} entries for everyone");
    }
}

/// #3915: a sit that first walks or waits, and a queue's take, end by the rule they start by.
#[test]
fn a_sit_ends_by_the_rule_it_starts_by() {
    // One tick as the world runs it: the bodies' step, then the commit, and what that answered.
    let tick = |b: &mut Bodies, world: &Tree| {
        let now = b.runner.now + 50_000;
        let ended = b.step_jointly_in(world, now, &mut sim::controller::Alone);
        assert!(ended.iter().all(|(_, how)| how.is_ok()), "{ended:?}");
        b.start_committed_in(world, Vec::new())
    };
    let scenes = ["walks", "waits", "takes"];
    for (scene, put_away) in scenes.iter().flat_map(|s| [(*s, false), (*s, true)]) {
        let (mut b, live, closed) = bench();
        b.closed = Arc::new(closed);
        let n = |name: &str| live.nodes[name];
        let (walker, moved, boxed, ground) = (n("walker"), n("moved"), n("box"), n("ground"));
        let mut place = place_at(moved, ground, (NOW.0, NOW.1 + 600));
        if scene == "waits" {
            // Where the other body stands.
            place = place_at(moved, ground, (10_000, 20_000));
            place.place.stand = [0, 900_000];
        }
        b.add_place(place).expect("its place");
        let before = import_eden::load(&facts(true)).unwrap().tree;
        let after = after(live, |header| put_into(header, moved, boxed));
        let id = Id::new(Scope([0x88; 16]), 15).unwrap();
        if scene == "takes" {
            let (queue, now) = (queue_for(walker, moved), b.runner.now);
            crate::orders::accept_in(&mut b, &before, &queue, walker, id, now, false)
                .expect("queued");
        } else {
            let asked = Asked {
                body: walker,
                actor: Actor::Soul(walker),
                ask: Ask::Sit { thing: moved },
                fallbacks: Vec::new(),
            };
            let started = b.start_committed_in(&before, vec![(id, asked)]);
            assert!(started.is_empty(), "{started:?}");
        }
        let begun = |b: &Bodies| match scene {
            "walks" => b.approach.contains_key(&id),
            "waits" => b.still_sit.contains_key(&id),
            _ => !b.waiting.is_empty(),
        };
        let mut ticks = 0;
        while !begun(&b) {
            ticks += 1;
            assert!(ticks < 2_000, "it {scene}");
            let said = tick(&mut b, &before);
            assert!(said.iter().all(|(_, r)| r.is_ok()), "{scene}: {said:?}");
        }
        let world = if put_away { after.tree() } else { &before };
        let mut refused = Vec::new();
        for _ in 0..2_000 {
            let said = tick(&mut b, world).into_iter();
            refused.extend(said.filter_map(|(i, r)| r.err().map(|r| (i, r.name, r.detail))));
            if b.slots.held_by(walker).is_some() || !refused.is_empty() {
                break;
            }
        }
        let held = b.slots.held_by(walker);
        println!("{scene}, put away {put_away}: after {ticks} ticks, {held:?}, {refused:?}");
        if put_away {
            let gone = crate::acts::gone_words(moved);
            assert_eq!(refused, [(id, "thing-missing", gone)], "{scene}");
            assert!(b.waiting.is_empty() && b.approach.is_empty());
            assert!(b.still_sit.is_empty() && b.sit_told.is_empty());
        } else if scene == "waits" {
            let names: Vec<_> = refused.iter().map(|r| (r.0, r.1)).collect();
            assert_eq!(names, [(id, "place-way-taken")]);
        } else {
            assert!(refused.is_empty(), "{scene}: {refused:?}");
        }
        let sits = !put_away && scene != "waits";
        assert_eq!(held, sits.then_some(moved), "{scene}");
    }
}

/// #3915: a move the world sends inside a tick commits nothing but itself: a sit that waits is left to the tick's own
/// commit, and answered there.
#[test]
fn a_move_of_the_worlds_own_leaves_a_waiting_sit_to_the_ticks_commit() {
    let (mut b, live, closed) = bench();
    b.closed = Arc::new(closed);
    let n = |name: &str| live.nodes[name];
    let (walker, holder, moved) = (n("walker"), n("holder"), n("moved"));
    let (boxed, ground) = (n("box"), n("ground"));
    let at = (0, 25_000);
    b.add_place(place_at(moved, ground, at)).expect("its place");
    let before = import_eden::load(&facts(true)).unwrap().tree;
    let after = after(live, |header| put_into(header, moved, boxed));
    let [sit, walk] = [16, 17].map(|k| Id::new(Scope([0x88; 16]), k).unwrap());
    let asked = |body: Id, ask: Ask| Asked {
        body,
        actor: Actor::Soul(body),
        ask,
        fallbacks: Vec::new(),
    };
    let sits = asked(walker, Ask::Sit { thing: moved });
    assert!(b.start_committed_in(&before, vec![(sit, sits)]).is_empty());
    let mut ticks = 0;
    while !b.reached.keys().any(|k| k.0 == walker) {
        ticks += 1;
        assert!(ticks < 2_000, "its reach is found");
        assert_eq!(until_ended(&mut b, &before, 1), None);
    }
    let goes = Ask::Walk {
        node: ground,
        point: Some(Vec3::new(12 * M, 0, 20 * M)),
        gait: None,
    };
    let own = b.start_own(vec![(walk, asked(holder, goes))]);
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(own[0].0 == walk && own[0].1.is_ok(), "{own:?}");
    assert!(b.asking(walker) && b.slots.held_by(walker).is_none());
    let said = b.start_committed_in(after.tree(), Vec::new());
    let names: Vec<_> = said
        .iter()
        .map(|(i, r)| (*i, r.as_ref().err().map(|r| r.name)))
        .collect();
    assert_eq!(names, [(sit, Some("thing-missing"))]);
}

/// #8812: the owner of a closed container that its owner sees into walks to a thing in it and is told how far it is;
/// another Soul's walk is refused in the words of a node that is not there. One whose rule
/// leaves the owner out hides it from the owner too.
#[test]
fn the_owner_of_a_closed_container_walks_to_what_is_in_it_and_nobody_else_does() {
    use replica::effects::{Body, Change, ChangeRec, Rest};
    use replica::world_model::End;
    let (mut b, live, _) = bench();
    let n = |name: &str| live.nodes[name];
    let (walker, holder, inside) = (n("walker"), n("holder"), n("inside"));
    let boxed = n("box");
    let (soul, link) = (
        Id::new(Scope([0xc1; 16]), 1).unwrap(),
        Id::new(live.nodes["world"].scope(), 3_000_000_001).unwrap(),
    );
    let to_soul = |link, ty: &str, from: Id| {
        let change = Change::Link {
            link,
            ty: Name::new(ty).unwrap(),
            ends: [from, soul],
            owner: End::First,
            audience: Audience::Everyone,
        };
        let rest = Rest::new();
        (from, Body::Changes(vec![ChangeRec { change, rest }]))
    };
    let body_of = Id::new(link.scope(), 3_000_000_002).unwrap();
    let now = after(live, |_| {
        vec![
            to_soul(link, "souls:owns", boxed),
            to_soul(body_of, "souls:body-of", walker),
        ]
    });
    let of = |rule: &str| {
        let entry = format!(r#"{{"closed": {{"audience": {{"rule": "{rule}"}}, "fields": []}}}}"#);
        crate::closed::Closed::of(&[("eden:box".to_owned(), json::parse(&entry).unwrap())])
    };
    let closed = of("owner");
    let world = World {
        tree: now.tree(),
        closed: &closed,
    };
    let to = b
        .goal(Some(&world), walker, inside, None)
        .expect("the owner walks to it");
    assert!(
        level(to.point(), Vec3::new(-8 * M, 0, 31 * M)) < 1_000,
        "{to:?}"
    );
    assert!(b.gap_of(Some(&world), inside, walker).is_some());
    let refused = b.goal(Some(&world), holder, inside, None).unwrap_err();
    assert_eq!(
        (refused.name, refused.detail),
        ("node-missing", replica::world_model::show(inside))
    );
    assert_eq!(b.gap_of(Some(&world), inside, holder), None);
    assert_eq!(b.thing_spot(Some(&world), holder, inside), None);
    // A rule that leaves the owner out: the owner is told what everybody is.
    let closed = of("creator");
    let world = World {
        tree: now.tree(),
        closed: &closed,
    };
    let refused = b.goal(Some(&world), walker, inside, None).unwrap_err();
    assert_eq!(refused.name, "node-missing");
    assert_eq!(b.gap_of(Some(&world), inside, walker), None);
}

/// #8833: a walk to a point in a node's own frame, which a refusal's place to stand is followed by, asks what a walk
/// to the node asks. A point on a node a closed container keeps from the asker is refused in the words of a node
/// that is not there, and its owner, who sees in, is not refused so; a point on a thing no body stands on is refused
/// `no-surface`, and one on the open ground is walked to as before.
#[test]
fn a_walk_to_a_point_on_a_node_asks_the_hiding_rule_and_for_a_floor() {
    use replica::effects::{Body, Change, ChangeRec, Rest};
    use replica::world_model::End;
    let (mut b, live, _) = bench();
    let n = |name: &str| live.nodes[name];
    let (walker, holder, inside, boxed) = (n("walker"), n("holder"), n("inside"), n("box"));
    let (soul, link) = (
        Id::new(Scope([0xc1; 16]), 1).unwrap(),
        Id::new(live.nodes["world"].scope(), 3_000_000_001).unwrap(),
    );
    let to_soul = |link, ty: &str, from: Id| {
        let change = Change::Link {
            link,
            ty: Name::new(ty).unwrap(),
            ends: [from, soul],
            owner: End::First,
            audience: Audience::Everyone,
        };
        let rest = Rest::new();
        (from, Body::Changes(vec![ChangeRec { change, rest }]))
    };
    let body_of = Id::new(link.scope(), 3_000_000_002).unwrap();
    let now = after(live, |_| {
        vec![
            to_soul(link, "souls:owns", boxed),
            to_soul(body_of, "souls:body-of", walker),
        ]
    });
    let entry = r#"{"closed": {"audience": {"rule": "owner"}, "fields": []}}"#;
    let closed = crate::closed::Closed::of(&[("eden:box".to_owned(), json::parse(entry).unwrap())]);
    let world = World {
        tree: now.tree(),
        closed: &closed,
    };
    let p = Some(Vec3::new(100_000, 0, 100_000));
    let kept = b.goal(Some(&world), holder, inside, p).unwrap_err();
    assert_eq!(
        (kept.name, kept.detail),
        ("node-missing", replica::world_model::show(inside)),
        "a point on a node kept from the asker"
    );
    let seen = b.goal(Some(&world), walker, inside, p).unwrap_err();
    assert_eq!(seen.name, "no-surface", "its owner sees it: no floor");
    let on_thing = b.goal(Some(&world), holder, boxed, p).unwrap_err();
    assert_eq!(
        (on_thing.name, on_thing.detail),
        ("no-surface", replica::world_model::show(boxed)),
        "a thing in the open that no body stands on"
    );
    let ground = b.town.ground;
    let at = b.pose(holder).expect("the holder stands").1;
    b.goal(Some(&world), holder, ground, Some(at))
        .expect("a point on the open ground");
}

/// #11675: a Soul sent to a point where a table stands goes beside it. A place the world gives there (a member's in an
/// activity, a seat's stand point) is that place or none: nobody sets out for a spot beside it.
#[test]
fn only_a_walk_a_soul_is_sent_on_goes_beside_what_stands_at_the_point() {
    let table = r#"{"id": "desk", "def": "core-table@1", "ref": "core-table@1", "parent": null,
        "pose": [4000, 0, 26000, 0], "world": [4000, 0, 26000, 0], "scale_ppm": 1000000, "name": "desk",
        "solids": [[0, 0, 600, 400, 0, 0, 750, 0, 0]]}"#;
    let (mut b, live, closed) = bench_with(&[table.to_owned()]);
    let (walker, ground) = (live.nodes["walker"], b.town.ground);
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let at = Vec3::new(4 * M, 0, 26 * M);
    let sent = b
        .goal(Some(&world), walker, ground, Some(at))
        .expect("beside it");
    let off = level(sent.point(), at);
    assert_eq!(sent.node, ground);
    assert!((600_000..=1_500_000).contains(&off), "{off} µm");
    let given = b.goal(None, walker, ground, Some(at)).unwrap_err();
    assert_eq!(given.name, "walk.no-ground-there", "{}", given.detail);
    // The same where the walks start: the world's own (a wind-down's, a follower's), then a Soul's.
    let asked = || Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node: ground,
            point: Some(at),
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    let order = |n: u64| Id::new(Scope([0xc2; 16]), n).unwrap();
    let own = b.start_own(vec![(order(1), asked())]);
    let refused = own.iter().find_map(|(_, r)| r.as_ref().err());
    assert_eq!(refused.map(|r| r.name), Some("walk.no-ground-there"));
    let started = b.start_committed_in(&live.tree, vec![(order(2), asked())]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
}

/// #11941: from a deck 2.4 m up, a walk the world itself sends to a point of the ground under that deck (a follower's to
/// where its leader stands) ends on the ground. The same point asked for by the Soul's own `walk x,z`, which names no
/// floor, is the one on its own storey, as before.
#[test]
fn i11941_a_place_known_to_be_on_the_ground_is_walked_to_on_the_ground_from_a_deck_over_it() {
    let steps: String = (1..12)
        .map(|k| {
            let (top, near) = (2_400 - 200 * k, 4_000 + 700 * (k - 1));
            let far = near + 700;
            format!(
                r#",{{"level": 0, "y": {top},
                    "polygon": [[-1500, {near}], [1500, {near}], [1500, {far}], [-1500, {far}]]}}"#
            )
        })
        .collect();
    let deck = format!(
        r#"{{"id": "deck", "def": "core-table@1", "ref": "core-table@1", "parent": null,
            "pose": [-16000, 0, -8000, 0], "world": [-16000, 0, -8000, 0], "scale_ppm": 1000000, "name": "deck",
            "solids": [], "floors": [{{"level": 0, "y": 2400,
                "polygon": [[-3000, -4000], [3000, -4000], [3000, 4000], [-3000, 4000]]}}{steps}]}}"#
    );
    let (mut b, live, _) = bench_on(&[deck], "deck/floor-0", [(0, 0), (1_500, -2_000)]);
    let (walker, ground) = (live.nodes["walker"], b.town.ground);
    let on = live.nodes["deck/floor-0"];
    assert_eq!(
        b.pose(walker).map(|p| p.0),
        Some(on),
        "it stands on the deck"
    );
    let asked = || Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node: ground,
            point: Some(Vec3::new(-17 * M, 0, -9 * M)),
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    let order = |n: u64| Id::new(Scope([0xc2; 16]), n).unwrap();
    let mut wrong = Vec::new();
    for (n, what, want) in [
        (1, "the world's own", ground),
        (2, "the Soul's own, by the point alone", on),
    ] {
        let ask = vec![(order(n), asked())];
        let started = match n {
            1 => b.start_own(ask),
            _ => b.start_committed_in(&live.tree, ask),
        };
        let to = b.runner.asks.get(&walker).map(|(t, _)| t.node);
        println!("#11941 | {what} | {started:?} | goes to {to:?}");
        if !started.iter().all(|(_, r)| r.is_ok()) || to != Some(want) {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// #11675: a point at a post, with ground within a walker's goal tolerance of it, is still the walk's own goal: the
/// spot tables grant the nearest place to it, not one beside the post on the walker's side.
#[test]
fn a_walk_to_a_point_by_a_post_is_still_sent_to_the_point() {
    let post = r#"{"id": "post", "def": "core-table@1", "ref": "core-table@1", "parent": null,
        "pose": [4000, 0, 26000, 0], "world": [4000, 0, 26000, 0], "scale_ppm": 1000000, "name": "post",
        "solids": [[0, 0, 50, 50, 0, 0, 2000, 0, 0]]}"#;
    let (mut b, live, closed) = bench_with(&[post.to_owned()]);
    let (walker, ground) = (live.nodes["walker"], b.town.ground);
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let at = Vec3::new(4 * M + 100_000, 0, 26 * M);
    let view = b.town.view_for(walker).unwrap();
    let me = *b.runner.controller.body(walker).unwrap();
    assert_eq!(
        view.level_under(&me, at),
        None,
        "too near the post to stand"
    );
    let sent = b
        .goal(Some(&world), walker, ground, Some(at))
        .expect("within a goal's tolerance");
    assert_eq!((sent.node, sent.point()), (ground, at));
}

/// #8833: a refusal's place to stand is told only to a Soul that may know it. A place on the floor of a closed
/// container, or in it at any depth, and a place by a thing in one, are not told to a Soul the container keeps out,
/// and are told to its owner, who sees in; a place on the open ground by a thing in the open is told to both; a node
/// that is not in the world is told to nobody.
#[test]
fn a_place_to_stand_in_a_closed_container_is_told_only_to_a_soul_that_sees_in() {
    use replica::effects::{Body, Change, ChangeRec, Place, Rest};
    use replica::intents::Stand;
    use replica::world_model::End;
    let (b, live, _) = bench();
    let n = |name: &str| live.nodes[name];
    let (walker, holder, inside, boxed, table) =
        (n("walker"), n("holder"), n("inside"), n("box"), n("table"));
    let ground = b.town.ground;
    let (soul, link) = (
        Id::new(Scope([0xc1; 16]), 1).unwrap(),
        Id::new(live.nodes["world"].scope(), 3_000_000_001).unwrap(),
    );
    let to_soul = |link, ty: &str, from: Id| {
        let change = Change::Link {
            link,
            ty: Name::new(ty).unwrap(),
            ends: [from, soul],
            owner: End::First,
            audience: Audience::Everyone,
        };
        let rest = Rest::new();
        (from, Body::Changes(vec![ChangeRec { change, rest }]))
    };
    let body_of = Id::new(link.scope(), 3_000_000_002).unwrap();
    let now = after(live, |_| {
        vec![
            to_soul(link, "souls:owns", boxed),
            to_soul(body_of, "souls:body-of", walker),
        ]
    });
    let kinds =
        json::parse(r#"{"eden:box": {"closed": {"audience": {"rule": "owner"}, "fields": []}}}"#)
            .unwrap();
    let place = |on: Id, about: Option<Id>| Place {
        stand: Stand {
            on,
            at: [1_000_000, 0, 2_000_000],
            again: true,
            carried: false,
        },
        about,
        bare: String::new(),
    };
    let closed = crate::closed::Closed::of(kinds.obj().unwrap());
    let tells = |p: &Place, body: Id| crate::acts::tells_stand(now.tree(), &closed, p, body);
    let gone = Id::new(Scope([0x99; 16]), 77).unwrap();
    // (the node to stand on, what the refusal is about, told to the one kept out, told to the owner)
    for (what, on, about, out, owner) in [
        (
            "the open ground, a thing in the open",
            ground,
            Some(table),
            true,
            true,
        ),
        ("the open ground, no thing", ground, None, true, true),
        ("the closed container's own floor", boxed, None, false, true),
        ("a node in the closed container", inside, None, false, true),
        (
            "the open ground, a thing in the closed container",
            ground,
            Some(inside),
            false,
            true,
        ),
        (
            "the open ground, by the closed container itself",
            ground,
            Some(boxed),
            true,
            true,
        ),
        ("a node that is not there", gone, None, false, false),
        (
            "a thing that is not there",
            ground,
            Some(gone),
            false,
            false,
        ),
    ] {
        let p = place(on, about);
        assert_eq!(
            (tells(&p, holder), tells(&p, walker)),
            (out, owner),
            "{what}"
        );
    }
}

/// #8812: a body held standing at a thing that was moved since the walking map heard of it, its Soul away: once off the
/// slot it walks back straight away from where the thing stands now, not from where it stood before.
#[test]
fn a_body_stood_up_at_a_moved_thing_steps_back_from_where_the_thing_is_now() {
    let (mut b, live, closed) = bench();
    b.closed = Arc::new(closed);
    let n = |name: &str| live.nodes[name];
    let (walker, moved, ground) = (n("walker"), n("moved"), n("ground"));
    // Its slot, filed where the thing is now: 600 mm south of it, the body's back to the open ground.
    let thing = Vec3::new(NOW.0 * 1_000, 0, NOW.1 * 1_000);
    let slot = Vec3::new(thing.x, 0, thing.z + 600_000);
    b.add_place(PlaceAt {
        thing: moved,
        place: replica::moves::Place {
            slot: 1,
            height: 0,
            stand: [0, 0],
        },
        point: slot,
        facing: Quat::from_yaw_mdeg(180_000).unwrap(),
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })
    .expect("its slot");
    let now = b.runner.now;
    b.slots
        .restore(
            &mut b.runner.controller,
            walker,
            (moved, Some(1)),
            None,
            None,
            Stance::Stand,
            now,
        )
        .expect("held standing in it");
    let started = b.stand_away(&live.tree, walker);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    assert!(b.step_back.contains_key(&walker), "it is to step back");
    // Twenty seconds: the rise, then a metre's walk. Each tick as the world runs it: the bodies' step, then the commit,
    // which starts the rise once the planner has its reach.
    for _ in 0..400 {
        let now = b.runner.now + 50_000;
        for (_, how) in b.step_jointly_in(&live.tree, now, &mut sim::controller::Alone) {
            assert_eq!(how, Ok(()), "a move of its ended so");
        }
        for (_, r) in b.start_committed_in(&live.tree, Vec::new()) {
            assert!(r.is_ok(), "the rise starts: {r:?}");
        }
    }
    assert_eq!(b.slots.held_by(walker), None, "off the slot");
    assert!(!b.step_back.contains_key(&walker) && !b.live.contains_key(&walker));
    let (frame, at) = b.pose(walker).expect("on the ground");
    assert_eq!(frame, ground);
    let back = Vec3::new(slot.x, 0, slot.z + STEP_BACK);
    assert!(
        level(at, back) < 100_000,
        "{at:?}: {} µm from the point straight back from the thing, {} µm from the slot",
        level(at, back),
        level(at, slot)
    );
}

/// A thing named `id` on the open ground at `at`, one box of it: its half sizes across x and z and its height, mm.
fn solid(id: &str, at: (i64, i64), half: (i64, i64), high: i64) -> String {
    let ((x, z), (hx, hz)) = (at, half);
    format!(
        r#"{{"id": "{id}", "def": "core-small@1", "ref": "core-small@1", "parent": null,
            "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "{id}",
            "solids": [[0, 0, {hx}, {hz}, 0, 0, {high}, 0, 0]]}}"#
    )
}

/// #8812: a low thing 450 mm from a wall, the walker on the wall's other side. The walk ends beside the thing on the
/// thing's own side of the wall, never across it; one walled in on every side keeps the thing's middle for its goal.
#[test]
fn a_walk_to_a_low_thing_beside_a_wall_ends_on_the_things_side_of_it() {
    let panel = |id: &str, x: i64, z: i64, half: (i64, i64)| solid(id, (x, z), half, 2_000);
    let more = [
        solid("low", (0, 20_000), (45, 42), 84),
        panel("wall", 0, 20_500, (4_000, 50)),
        solid("shut-in", (0, 12_000), (45, 42), 84),
        panel("north", 0, 11_550, (500, 50)),
        panel("south", 0, 12_450, (500, 50)),
        panel("west", -450, 12_000, (50, 500)),
        panel("east", 450, 12_000, (50, 500)),
    ];
    let (mut b, live, closed) = bench_with(&more);
    b.closed = Arc::new(closed);
    let n = |name: &str| live.nodes[name];
    let (walker, low, shut) = (n("walker"), n("low"), n("shut-in"));
    let thing = Vec3::new(0, 0, 20 * M);
    let id = Id::new(Scope([0x88; 16]), 21).unwrap();
    let asked = Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node: low,
            point: None,
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    let ended = until_ended(&mut b, &live.tree, 2_000).expect("the walk ends");
    let at = b.pose(walker).expect("on the ground").1;
    let told = b.away_of.get(&id).copied();
    println!("{ended:?} at {at:?}, told {told:?}");
    assert_eq!(ended, (id, Ok(())));
    assert!(at.z < 20_450_000, "across the wall: {at:?}");
    let off = level(at, thing);
    assert!(
        (182_000..1_000_000).contains(&off),
        "{off} µm from its middle"
    );

    let closed = Arc::clone(&b.closed);
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let to = b.goal(Some(&world), walker, shut, None).expect("a goal");
    let middle = Vec3::new(0, 0, 12 * M);
    assert!(level(to.point(), middle) < 1_000, "{to:?}");
}

/// #12211: one whose Soul is away is not put through a wall. Seated with walls on every side it keeps its seat, however
/// often it is asked; on open ground the same seat lets it go.
#[test]
fn i12211_one_who_is_away_keeps_a_seat_with_no_way_out_of_it() {
    let panel = |id: &str, x: i64, z: i64, half: (i64, i64)| solid(id, (x, z), half, 2_000);
    let walled = [
        solid("stool", (0, 12_000), (150, 150), 450),
        panel("north", 0, 11_550, (500, 50)),
        panel("south", 0, 12_450, (500, 50)),
        panel("west", -450, 12_000, (50, 500)),
        panel("east", 450, 12_000, (50, 500)),
    ];
    for (more, shut) in [(&walled[..1], false), (&walled[..], true)] {
        let (mut b, live, closed) = bench_with(more);
        b.closed = Arc::new(closed);
        let (walker, stool, ground) = (
            live.nodes["walker"],
            live.nodes["stool"],
            live.nodes["ground"],
        );
        b.add_place(place_at(stool, ground, (0, 12_000)))
            .expect("its place");
        let now = b.runner.now;
        b.slots
            .restore(
                &mut b.runner.controller,
                walker,
                (stool, Some(1)),
                None,
                None,
                Stance::Sit,
                now,
            )
            .expect("held seated in it");
        for asked in 0..3 {
            let started = b.stand_away(&live.tree, walker);
            println!("#12211: walled in {shut}, asked {asked}: {started:?}");
            for _ in 0..200 {
                let now = b.runner.now + 50_000;
                b.step_jointly_in(&live.tree, now, &mut sim::controller::Alone);
                b.start_committed_in(&live.tree, Vec::new());
            }
            let held = b.slots.held_by(walker);
            assert_eq!(held, shut.then_some(stool), "walled in {shut}: {asked}");
        }
    }
}

/// #8812: a low thing wide enough to stand on, as the ground measures it (a mat 700 by 1800 mm, 50 mm high), is walked
/// onto as before; one narrower than a body's footprint is walked up to.
#[test]
fn a_walk_to_a_low_thing_a_body_stands_on_ends_on_it() {
    let more = [
        solid("mat", (0, 32_000), (350, 900), 50),
        solid("strip", (6_000, 32_000), (270, 900), 50),
    ];
    let (mut b, live, closed) = bench_with(&more);
    let n = |name: &str| live.nodes[name];
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let mut off = |name: &str, x: i64| {
        let to = b.goal(Some(&world), n("walker"), n(name), None);
        let to = to.expect("a goal").point();
        println!("{name}: {to:?}");
        level(to, Vec3::new(x, 0, 32 * M))
    };
    let (mat, strip) = (off("mat", 0), off("strip", 6 * M));
    assert!(strip > 500_000, "the strip: {strip} µm from its middle");
    assert!(mat < 1_000, "on the mat: {mat} µm from its middle");
}

/// #11708: a room so full that one body has room at its table, with a wide open doorway to the next room. The first who
/// comes is at the table. With another there already, the next is told by its walk who stands there and what to do: it
/// is neither sent to a place in the next room, 3 m off and in plain sight of the table, nor told that it has come.
#[test]
fn i11708_a_walk_to_a_table_in_a_full_room_is_told_who_stands_there() {
    let filled = |id: &str, at: (i64, i64), half: (i64, i64), high: i64| {
        solid(id, at, half, high)
            .replace(
                r#""parent": null"#,
                r#""parent": "building", "slot": {"room": "r0c"}"#,
            )
            .replace(&format!(r#""world": [{}, 0, {}, 0], "#, at.0, at.1), "")
    };
    // About the north room's middle, (500, 3000): what is free is 1.2 m wide, from the table to the doorway in the
    // room's east wall.
    let full = [
        filled("desk", (400, 0), (300, 300), 735),
        filled("west", (-1_150, 0), (1_250, 600), 2_000),
        filled("north", (-25, 1_750), (2_375, 1_150), 2_000),
        filled("south", (-25, -1_750), (2_375, 1_150), 2_000),
    ];
    for taken in [false, true] {
        let holder = if taken {
            (1_550, 3_000)
        } else {
            (7_000, -4_700)
        };
        let (mut b, live, closed) = bench_on(&full, "building/floor-0", [(6_000, 3_000), holder]);
        b.closed = Arc::new(closed);
        let n = |name: &str| live.nodes[name];
        let id = Id::new(Scope([0x88; 16]), 43).unwrap();
        let asked = Asked {
            body: n("walker"),
            actor: Actor::Soul(n("walker")),
            ask: Ask::Walk {
                node: n("desk"),
                point: None,
                gait: None,
            },
            fallbacks: Vec::new(),
        };
        let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        let ended = until_ended(&mut b, &live.tree, 4_000);
        let (_, at) = b.pose(n("walker")).expect("standing");
        let said = b.no_spot.get(&id).map(|r| r.detail.clone());
        println!("#11708 taken {taken}: {ended:?} at {at:?}, {said:?}");
        if !taken {
            assert_eq!(ended, Some((id, Ok(()))));
            assert!(at.x < 2_600_000, "in the table's room: {at:?}");
            continue;
        }
        assert_eq!(ended, Some((id, Err("spot-none-free".to_owned()))));
        let said = said.expect("why");
        let who = replica::world_model::show(n("holder"));
        assert!(said.contains(&format!("{who} is there; next: ")), "{said}");
        assert!(said.len() <= 240, "{said}");
    }
}

/// #12038: a Soul on its way past somebody is sent to a table where every place is taken, or to a point with no ground
/// near it. Its walk is refused while it is inside the other's room: it steps straight back out, stands there with both
/// bodies' room and stays, the refusal its Soul's. One stopped at the same place by its own Soul stays there (#5774).
#[test]
fn i12038_a_walk_refused_beside_somebody_steps_out_of_their_room() {
    let full = [
        ("desk", (400, 0), (300, 300), 735),
        ("west", (-1_150, 0), (1_250, 600), 2_000),
        ("north", (-25, 1_750), (2_375, 1_150), 2_000),
        ("south", (-25, -1_750), (2_375, 1_150), 2_000),
    ]
    .map(|(id, at, half, high)| {
        solid(id, at, half, high)
            .replace(
                r#""parent": null"#,
                r#""parent": "building", "slot": {"room": "r0c"}"#,
            )
            .replace(&format!(r#""world": [{}, 0, {}, 0], "#, at.0, at.1), "")
    });
    let both = Size::Standard.apart_mm(Size::Standard) * 1_000;
    let dist = |a: Vec3, b: Vec3| ((a.x - b.x).pow(2) + (a.z - b.z).pow(2)).isqrt();
    for refused in [Some("spot-none-free"), Some("spot-none-near"), None] {
        let (mut b, live, closed) =
            bench_on(&full, "building/floor-0", [(6_000, 3_000), (1_550, 3_000)]);
        b.closed = Arc::new(closed);
        let n = |name: &str| live.nodes[name];
        let (me, floor) = (n("walker"), n("building/floor-0"));
        let other = Id::new(Scope([0x77; 16]), 12_038).unwrap();
        let on = Frame {
            node: floor,
            slot: None,
        };
        let still = Vec3::new(6_000_000, 0, 0);
        let stands = b.town.surfaces[&floor]
            .place(other, on, still, Quat::IDENTITY)
            .expect("placed");
        b.add_body(humanoid(), stands).expect("added");
        let order = |k: u64| Id::new(Scope([0x88; 16]), k).unwrap();
        let walk = |node: Id, point: Option<Vec3>| Asked {
            body: me,
            actor: Actor::Soul(me),
            ask: Ask::Walk {
                node,
                point,
                gait: None,
            },
            fallbacks: Vec::new(),
        };
        let past = walk(floor, Some(Vec3::new(6_000_000, 0, -3_000_000)));
        let started = b.start_committed_in(&live.tree, vec![(order(1), past)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        let at = |b: &Bodies| b.pose(me).expect("standing").1;
        let still = b.pose(other).expect("standing").1;
        let step = |b: &mut Bodies| {
            let now = b.runner.now + 50_000;
            b.step_jointly_in(&live.tree, now, &mut sim::controller::Alone)
        };
        for _ in 0..400 {
            if dist(at(&b), still) < both - 100_000 {
                break;
            }
            step(&mut b);
        }
        let stopped = at(&b);
        assert!(dist(stopped, still) < both - 100_000, "never beside it");
        if refused.is_none() {
            assert!(b.cancel(order(1)).is_some());
        }
        if let Some(name) = refused {
            let ask = match name {
                "spot-none-free" => walk(n("desk"), None),
                _ => walk(floor, Some(Vec3::new(900 * M, 0, 900 * M))),
            };
            let started = b.start_committed_in(&live.tree, vec![(order(2), ask)]);
            assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
            // The walk it was on gives way to the new order first; both can end in one tick.
            let mut ended = Vec::new();
            for _ in 0..400 {
                ended.extend(step(&mut b));
                if ended.len() >= 2 {
                    break;
                }
            }
            let gave_way = (order(1), Err("claim-taken".to_owned()));
            assert_eq!(ended, vec![gave_way, (order(2), Err(name.to_owned()))]);
        }
        let mut asides = 0;
        for _ in 0..200 {
            step(&mut b);
            asides += std::mem::take(&mut b.wind_log)
                .iter()
                .flat_map(|e| e.events.iter().flatten())
                .filter(|v| v.name.as_str() == "souls:step-aside")
                .count();
        }
        let end = at(&b);
        let (was, gap, moved) = (dist(stopped, still), dist(end, still), dist(end, stopped));
        println!(
            "#12038 {refused:?}: {was} um from the other, then {gap}; moved {moved}, steps {asides}"
        );
        if refused.is_none() {
            assert!(
                moved <= 1_000 && asides == 0,
                "it stays where it was stopped"
            );
            continue;
        }
        assert!(
            gap >= both - 20_000,
            "{gap} um from the other, inside both radii ({both})"
        );
        assert!(moved <= 1_000_000, "a step, no walk: {moved} um");
        assert_eq!(asides, 1, "one step");
        for _ in 0..200 {
            step(&mut b);
        }
        assert_eq!(at(&b), end, "and there it stands");
    }
}

/// #8812 point 3, by hand: why a walk to a thing on the Mars hall's projector table ended 1.42 m from the table. Prints
/// each place the spot table tries round the table's middle (the fine ones out to 400 mm, then rings 700 mm apart),
/// and the nearest clear ground on a 50 mm grid. With the table at the foot of the tiers' stair (before #8413) no place
/// nearer than the third ring was clear, and the nearest ground joined to where the walk ended was 1,336 mm from the
/// table: the walk was within 87 mm of the best there.
#[test]
#[ignore = "by hand: needs the Mars template's facts file (MARS_FACTS; tests/mars.rs)"]
fn i8812_the_places_round_the_projector_table() {
    let facts = std::env::var("MARS_FACTS").expect("MARS_FACTS");
    let text = std::fs::read_to_string(facts).expect("the facts");
    let (im, seeded) = (
        import_eden::load(&text).expect("Mars"),
        import_eden::load(&text).expect("Mars"),
    );
    let (ground, table) = (im.nodes["ground"], im.nodes["e_d79f8ab5"]);
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = Town::new(
        im.tree,
        ground,
        sim::links::Doors::new(header, im.rules, next),
    )
    .expect("the map");
    let tree = &seeded.tree;
    let r = select::resolve(tree, &Spot::Middle(table), None, &|_, _| false).expect("its middle");
    let spot::Spot::Stand(t) = spot::once(&r) else {
        panic!("a point")
    };
    let (on, middle) = (t.node, t.point());
    let view = town.view();
    // A place to stand with no passage over it: asked from the place itself, so nothing else can refuse it.
    let clear = |p: Vec3| view.stand_reached(on, p, (on, p)).is_some();
    let shape = |p: Vec3| select::gap(tree, table, on, p).expect("the gap to its shape") / 1000;
    println!("the table's middle {middle:?} on {on:?}");
    let at = |p: Vec3, r: i64, k: i64, n: i64| {
        let off = Quat::from_yaw_mdeg(k * 360_000 / n)
            .and_then(|q| q.rotate(Vec3::new(0, 0, r)))
            .unwrap();
        Vec3::new(p.x + off.x, p.y, p.z + off.z)
    };
    let fine = (1..=4).map(|i| (i * sim::spots::NEAR_PITCH, sim::spots::NEAR_EACH));
    let rings = (1..=4).map(|i| (i * sim::spots::PITCH, 6_283 * i / 1_000));
    let mut tried: Vec<(i64, i64, Vec3)> = Vec::new();
    for (r, n) in fine.chain(rings) {
        for k in 0..n {
            let p = at(middle, r, k, n);
            let why = match (view.on_map(on, p), clear(p)) {
                (false, _) => "no ground to stand on",
                (true, false) => "in a passage",
                (true, true) => "clear",
            };
            if clear(p) {
                tried.push((r / 1000, shape(p), p));
            }
            println!(
                "ring {} mm, {k} of {n}: {} mm from its shape: {why}",
                r / 1000,
                shape(p)
            );
        }
    }
    // Which of the places tried are joined to which: a walk reaches only those on its own side.
    for (r, gap, p) in &tried {
        let joined: Vec<i64> = tried
            .iter()
            .filter(|(_, _, q)| view.stand_reached(on, *p, (on, *q)).is_some())
            .map(|(r, _, _)| *r)
            .collect();
        println!(
            "clear at ring {r} mm, {gap} mm from its shape, {p:?}: joined to rings {joined:?}"
        );
    }
    let mut free: Vec<(i64, i64, Vec3)> = Vec::new();
    for x in -60..=60 {
        for z in -60..=60 {
            let p = Vec3::new(middle.x + x * 50_000, middle.y, middle.z + z * 50_000);
            if clear(p) {
                free.push((shape(p), level(p, middle) / 1000, p));
            }
        }
    }
    free.sort_unstable_by_key(|(s, m, _)| (*s, *m));
    println!(
        "on the grid, {} clear; nearest its shape: {:?}",
        free.len(),
        &free[..free.len().min(5)]
    );
    // The same, only of those joined to a place tried past the second ring, where the walk of #8795 ended.
    let far: Vec<Vec3> = tried
        .iter()
        .filter(|(r, _, _)| *r > 1_400)
        .map(|(_, _, p)| *p)
        .collect();
    let joined = free.iter().filter(|(_, _, p)| {
        far.iter()
            .any(|q| view.stand_reached(on, *p, (on, *q)).is_some())
    });
    println!(
        "nearest its shape, joined to where the walk ended: {:?}",
        joined.take(5).collect::<Vec<_>>()
    );
    free.sort_unstable_by_key(|(_, m, _)| *m);
    println!("nearest its middle: {:?}", &free[..free.len().min(5)]);
    assert!(!free.is_empty());
}

/// #9380. A person inside the pen stands within the room of every dry fine
/// place. A worker on the outside has none until the opposite wall is removed.
#[test]
fn i9380_an_occupied_point_across_a_wall_is_of_no_use_without_a_way_in() {
    use crate::engine::steps::{comes_to, station_points};
    let mut walls = vec![
        solid("north", (10_000, 20_900), (1_000, 50), 2_000),
        solid("east", (10_900, 20_000), (50, 1_000), 2_000),
        solid("west", (9_100, 20_000), (50, 1_000), 2_000),
        solid("south", (10_000, 19_100), (1_000, 50), 2_000),
    ];
    for shut in [true, false] {
        let (b, live, _) = bench_with(&walls);
        let node = b.town.ground;
        let at = Vec3::new(10 * M, 0, 20_700_000);
        let worker = live.nodes["walker"];
        let inside = live.nodes["holder"];
        let c = &b.runner.controller;
        assert!(!b.town.may_walk_to(c.body(worker).unwrap(), at));
        let dry = station_points(&b, inside, node, at).expect("standing points on the inside");
        assert!(
            dry.iter()
                .all(|&p| level(p, c.body(inside).unwrap().pose.position) < 700_000)
        );
        let from_outside = station_points(&b, worker, node, at);
        if shut {
            assert!(from_outside.is_none());
        } else {
            assert_eq!(from_outside, Some(dry));
        }
        // #6499: whose turn it is comes to such a place too.
        assert!(comes_to(&b, inside, node, at));
        assert_eq!(comes_to(&b, worker, node, at), !shut);
        walls.pop();
    }
}

/// #10188: a walk to a desk 4.2 m away with another body at rest right beside where it starts, on the desk's side. It
/// goes round that body and ends `done` at the desk, as it does with the other far off (before, it ended `done` beside
/// its start, 3.6 m from the desk). On the open ground, and in the east room of the building, whose floor has a frame of
/// its own, moved 60 m and turned 33 degrees.
#[test]
fn a_walk_to_a_desk_ends_at_the_desk_past_the_body_beside_its_start() {
    let outside = solid("desk", (-30_000, 27_000), (700, 350), 750);
    // In the room's own frame: its middle is at (5.5, 0) m of the building's.
    let inside = outside
        .replace(
            r#""parent": null"#,
            r#""parent": "building", "slot": {"room": "r0d"}"#,
        )
        .replace(
            r#""pose": [-30000, 0, 27000, 0], "world": [-30000, 0, 27000, 0]"#,
            r#""pose": [-700, 0, -1200, 0]"#,
        );
    let places = [
        (&outside, "ground", (-30_000, 27_000), 1),
        (&inside, "building/floor-0", (4_800, -1_200), -1),
    ];
    for (desk, floor, (x, z), side) in places {
        // Beside the start, and out of the way at the desk's other side.
        for (dx, dz) in [(1_300, -3_000), (2_000, 3_000)] {
            let start = (x + 2_259, z + side * 3_572);
            let other = (x + dx, z + side * dz);
            let (mut b, live, closed) = bench_on(std::slice::from_ref(desk), floor, [start, other]);
            b.closed = Arc::new(closed);
            let walker = live.nodes["walker"];
            let id = Id::new(Scope([0x88; 16]), 31).unwrap();
            let asked = Asked {
                body: walker,
                actor: Actor::Soul(walker),
                ask: Ask::Walk {
                    node: live.nodes["desk"],
                    point: None,
                    gait: None,
                },
                fallbacks: Vec::new(),
            };
            let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
            assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
            let ended = until_ended(&mut b, &live.tree, 1_000);
            let (on, at) = b.pose(walker).expect("standing");
            let off = level(at, Vec3::new(x * 1_000, 0, z * 1_000)) / 1_000;
            let told = b.away_of.get(&id).map(|a| a.1);
            let what = format!("on {floor}, the other at {other:?} mm");
            println!("{what}: {ended:?} at {at:?}, {off} mm from its middle, told {told:?}");
            assert_eq!(ended, Some((id, Ok(()))), "{what}");
            assert_eq!(on, live.nodes[floor], "{what}");
            assert!(off < 1_100, "{what}: {off} mm from the desk's middle");
            assert!(told.is_some_and(|mm| mm < 500), "{what}: {told:?}");
        }
    }
}

/// #8145: a place under something too low for one's head alone. A usual body is told to wait for it by the clock, as is a
/// tall one, though no walk leads that one there; a place walled off waits for the ground, whoever asks.
#[test]
fn a_place_too_low_for_a_head_is_tried_again_by_the_clock() {
    use replica::kinds::sizes::Build;
    let hung = r#"{"id": "low", "def": "core-small@1", "ref": "core-small@1", "parent": null,
        "pose": [0, 0, 22000, 0], "world": [0, 0, 22000, 0], "scale_ppm": 1000000, "name": "low",
        "solids": [[0, 0, 600, 600, 0, 1850, 1950, 0, 0]]}"#;
    let more = [
        hung.to_owned(),
        solid("north", (10_000, 20_900), (1_000, 50), 2_000),
        solid("east", (10_900, 20_000), (50, 1_000), 2_000),
        solid("west", (9_100, 20_000), (50, 1_000), 2_000),
        solid("south", (10_000, 19_100), (1_000, 50), 2_000),
    ];
    let (mut b, live, _) = bench_with(&more);
    let (ground, walker) = (b.town.ground, live.nodes["walker"]);
    let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
    let header = replica::effects::Header::read(&fixture).unwrap();
    let e = crate::engine::Engine::new(header, live.rules.clone(), Vec::new(), Scope([0x81; 16]));
    let (build, under, shut) = (
        Id::new(Scope([0x81; 16]), 1).unwrap(),
        Vec3::new(0, 0, 22 * M),
        Vec3::new(10 * M, 0, 20 * M),
    );
    for height_mm in [1_750, 2_000] {
        let size = Build {
            height_mm,
            ..Build::STANDARD
        };
        b.runner.controller.admit_height(walker, size).unwrap();
        let m = b.runner.controller.body(walker).unwrap();
        assert_eq!(b.town.may_walk_to(m, under), height_mm == 1_750);
        assert_eq!(b.town.low_at(m, ground, under), height_mm == 2_000);
        let kept = |at| e.kept_off(&live.tree, &b, (build, walker), (ground, at), 0, true);
        let (low, wall) = (kept(under), kept(shut));
        assert!(!low.due(59_999_999) && low.due(60 * M), "{height_mm} mm");
        assert!(!wall.due(i64::MAX), "{height_mm} mm");
    }
}

/// A walk to a point on open ground, with nothing standing near it, ends with the body facing the way it went, and a
/// restart keeps it so: the world reads each body's row back as it was written, walks nobody again and turns nobody.
#[test]
fn a_walk_to_open_ground_ends_facing_the_way_it_went_and_a_restart_turns_nobody() {
    let at = [(-34_000, 30_000), (10_000, 20_000)];
    let (mut b, live, closed) = bench_at(&[], at);
    b.closed = Arc::new(closed);
    let (walker, ground) = (live.nodes["walker"], live.nodes["ground"]);
    let goal = Vec3::new(-40 * M, 0, 30 * M);
    let near = notable_near(&live.tree, ground, goal, &|id| id == walker);
    assert_eq!(near, None, "nothing there to turn to");
    let ahead = |b: &Bodies| {
        let pose = b.runner.controller.body(walker).unwrap().pose;
        pose.orientation.rotate(Vec3::new(M, 0, 0)).unwrap()
    };
    assert_eq!(ahead(&b), Vec3::new(M, 0, 0), "it starts facing east");
    let id = Id::new(Scope([0x88; 16]), 21).unwrap();
    let asked = Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node: ground,
            point: Some(goal),
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    let ended = until_ended(&mut b, &live.tree, 2_000);
    assert_eq!(ended, Some((id, Ok(()))));
    assert_eq!(until_ended(&mut b, &live.tree, 3), None);
    let west = ahead(&b);
    assert!(west.x < -999_000, "it walked west: {west:?}");

    // What the log and a checkpoint hold of it, read back into a world that starts from it.
    let rows: Vec<_> = b
        .placed()
        .iter()
        .map(|(i, (p, s))| row(*i, p, *s))
        .collect();
    let back: Placed = rows
        .iter()
        .map(|r| read_row(r).expect("reads back"))
        .map(|(i, p, s)| (i, (p, s)))
        .collect();
    let town = bench_at(&[], at).0.town;
    let bodies: Vec<_> = back
        .iter()
        .map(|(i, (p, _))| town.surfaces[&ground].place(*i, p.frame, p.position, p.orientation))
        .collect();
    let mut again = Bodies::new(town, 50_000).expect("the bodies");
    for m in bodies {
        let m = m.expect("where it stood");
        again.add_body_at(humanoid(), m, &back).expect("added");
    }
    again.begin(b.runner.now);
    assert_eq!(until_ended(&mut again, &live.tree, 200), None);
    assert_eq!(again.placed(), b.placed(), "every body as it stood");
}

/// #11335: a walk to open ground ends turned to the nearest thing there, but not for who leads another by the hand: the
/// other stands at its side, so it keeps the way it went.
#[test]
fn i11335_who_leads_another_by_the_hand_ends_a_walk_facing_the_way_it_went() {
    let at = [(-34_000, 30_000), (-34_000, 30_600)];
    for hand_in_hand in [false, true] {
        let post = solid("post", (-40_000, 33_000), (100, 100), 1_000);
        let (mut b, live, closed) = bench_at(&[post], at);
        b.closed = Arc::new(closed);
        let (walker, ground) = (live.nodes["walker"], live.nodes["ground"]);
        let other = live.nodes["holder"];
        if hand_in_hand {
            b.runner.holding_each_other([(walker, other)]);
        }
        let goal = Vec3::new(-40 * M, 0, 30 * M);
        let near = notable_near(&live.tree, ground, goal, &|id| id == walker || id == other);
        assert!(near.is_some(), "the post stands there to turn to");
        let id = Id::new(Scope([0x88; 16]), 21).unwrap();
        let asked = Asked {
            body: walker,
            actor: Actor::Soul(walker),
            ask: Ask::Walk {
                node: ground,
                point: Some(goal),
                gait: None,
            },
            fallbacks: Vec::new(),
        };
        let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        let ended = until_ended(&mut b, &live.tree, 2_000);
        assert_eq!(ended, Some((id, Ok(()))));
        assert_eq!(until_ended(&mut b, &live.tree, 3), None);
        let pose = b.runner.controller.body(walker).unwrap().pose;
        let ahead = pose.orientation.rotate(Vec3::new(M, 0, 0)).unwrap();
        if hand_in_hand {
            assert!(ahead.x < -999_000, "west, as it walked: {ahead:?}");
        } else {
            assert!(ahead.z > 990_000, "alone, to the post: {ahead:?}");
        }
    }
}

/// A place to stand on is walked to by standing on it. A lawn 24 m square whose corner nearest the walker, or whose
/// middle too, is under a house: the walk ends on the lawn, beside the house. Before, it stepped back from the corner
/// and was done outside. With that corner free it ends where it did, 0.6 m in. A lawn or a path that things cover whole
/// is refused by name; one that one thing covers is walked to beside that; under a deck, it is stood on up there. A pond
/// with a boat on its middle is no ground to stand on: it is walked to from its shore, as one without the boat.
#[test]
fn a_place_to_stand_on_is_walked_to_by_standing_on_it() {
    let shape = "[[-12000, -12000], [12000, -12000], [12000, 12000], [-12000, 12000]]";
    let place = |of: &str, shape: &str| {
        format!(r#"{{"id": "place", "of": "{of}", "kind": "test", "name": "a place", {shape}}}"#)
    };
    let lawn = place("area", &format!(r#""polygon": {shape}"#));
    let pond = place("water", &format!(r#""polygon": {shape}, "level": -200"#));
    let line = r#""line": [[-12000, 12000], [12000, 12000]], "width": 0"#;
    let path = place("path", line);
    let house = |id: &str, at, half| solid(id, at, half, 2_500);
    let corner = house("corner", (11_500, 11_500), (1_400, 1_700));
    let middle = house("middle", (0, 0), (2_000, 2_000));
    let over = house("over", (0, 0), (14_000, 14_000));
    let west = house("west", (-7_000, 0), (7_000, 14_000));
    let east = house("east", (7_000, 0), (7_000, 14_000));
    let boat = house("boat", (0, 0), (2_000, 1_000));
    // Where the walk is sent, mm, and how far that is from the place.
    let sent = |more: &[String]| {
        let (mut b, live, closed) = bench_at(more, [(22_000, 22_000), (28_000, -28_000)]);
        let world = World {
            tree: &live.tree,
            closed: &closed,
        };
        let (walker, node) = (live.nodes["walker"], live.nodes["place"]);
        let to = b.goal(Some(&world), walker, node, None);
        let to = to.map(|t| {
            let gap = select::gap(&live.tree, node, t.node, t.point()).unwrap();
            ([t.point().x / 1_000, t.point().z / 1_000], gap / 1_000)
        });
        to.map_err(|e| (e.name, e.detail))
    };
    let on = |what: &str, more: &[String]| {
        let to = sent(more);
        println!("a walk to {what}: {to:?}");
        to.unwrap_or_else(|e| panic!("{what}: {e:?}"))
    };
    let (free, gap) = on("a free lawn", std::slice::from_ref(&lawn));
    assert!(free.iter().all(|v| (v - 11_576).abs() <= 1), "{free:?}");
    assert_eq!(gap, 0);
    for (what, more) in [
        (
            "a lawn, its corner built on",
            vec![lawn.clone(), corner.clone()],
        ),
        (
            "a lawn, its corner and its middle built on",
            vec![lawn.clone(), corner.clone(), middle],
        ),
    ] {
        let (at, gap) = on(what, &more);
        assert_eq!(gap, 0, "{what}: on it");
        // The house's near sides, x 10100 and z 9800: a body beside it, no more than 4 m from the corner.
        let beside = at.iter().all(|v| *v > 7_000) && (at[0] < 10_100 || at[1] < 9_800);
        assert!(beside, "{what}: beside the house: {at:?}");
    }
    let half_way = house("half-way", (0, 12_000), (2_000, 2_000));
    let more = [path.clone(), half_way, corner.clone()];
    let (at, gap) = on("a path, its middle and its near end built on", &more);
    assert!(gap <= 600, "within a step of the path: {at:?}, {gap} mm");
    for (what, place) in [("a lawn", &lawn), ("a path", &path)] {
        let (at, gap) = on("one that one thing covers", &[place.clone(), over.clone()]);
        assert!(gap > 0, "{what}: beside that thing: {at:?}");
        let more = [place.clone(), west.clone(), east.clone()];
        let (name, detail) = sent(&more).expect_err(what);
        assert_eq!(name, "walk.no-ground-there", "{what}");
        assert!(detail.contains("is built over"), "{what}: {detail}");
    }
    // Covered whole by a deck a step high, it is stood on up there.
    let deck = r#"{"id": "deck", "def": "core-small@1", "ref": "core-small@1", "parent": null,
        "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "deck",
        "floors": [{"level": 0, "y": 200,
            "polygon": [[-13000, -13000], [13000, -13000], [13000, 13000], [-13000, 13000]]}]}"#;
    let (at, gap) = on("a lawn under a deck", &[lawn.clone(), deck.to_owned()]);
    assert_eq!(gap, 0, "on the deck over it: {at:?}");
    let shore = on("a pond", std::slice::from_ref(&pond));
    assert!(shore.1 >= 500, "from its shore: {shore:?}");
    assert_eq!(on("a pond with a boat", &[pond, boat]), shore);

    // Walked: done, on the lawn.
    let more = [lawn, corner];
    let (mut b, live, closed) = bench_at(&more, [(22_000, 22_000), (28_000, -28_000)]);
    b.closed = Arc::new(closed);
    let (walker, node) = (live.nodes["walker"], live.nodes["place"]);
    let id = Id::new(Scope([0x88; 16]), 43).unwrap();
    let asked = Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node,
            point: None,
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    assert_eq!(until_ended(&mut b, &live.tree, 2_000), Some((id, Ok(()))));
    assert_eq!(b.away_of.get(&id), Some(&(node, 0)), "on it");
}

/// What the search for a free place costs at its worst: a lawn 40 m square with 225 things that leave no room between
/// them, each point round its edge and round its middle tried. Printed, with the same lawn free beside it; a walk asks
/// for it twice, both as it starts.
#[test]
#[allow(clippy::disallowed_methods)]
fn the_search_for_a_free_place_on_a_full_lawn_is_measured() {
    let lawn = r#"{"id": "place", "of": "area", "kind": "test", "name": "a place",
        "polygon": [[-20000, -20000], [20000, -20000], [20000, 20000], [-20000, 20000]]}"#;
    let full = (0..225).map(|k| {
        let at = (k % 15 * 2_800 - 19_600, k / 15 * 2_800 - 19_600);
        solid(&format!("thing-{k}"), at, (1_300, 1_300), 2_500)
    });
    let full: Vec<String> = std::iter::once(lawn.to_owned()).chain(full).collect();
    for (what, more) in [("free", &full[..1]), ("full", &full[..])] {
        let (mut b, live, closed) = bench_at(more, [(24_000, 24_000), (28_000, -28_000)]);
        let world = World {
            tree: &live.tree,
            closed: &closed,
        };
        let (walker, node) = (live.nodes["walker"], live.nodes["place"]);
        let mut took: Vec<u128> = Vec::new();
        for _ in 0..20 {
            let from = std::time::Instant::now();
            let to = b.goal(Some(&world), walker, node, None);
            took.push(from.elapsed().as_micros());
            assert_eq!(to.is_ok(), what == "free", "{what}: {to:?}");
        }
        took.sort_unstable();
        println!(
            "a {what} lawn: median {} us, most {} us",
            took[10], took[19]
        );
    }
}

/// #11708: a walk to a room by its id, and to the table on its middle, from the next room, by the wall between them:
/// 3.5 m through the wall and some 11 m by the doors. It goes round, as it does to the bare room. Before, the place it
/// stood on was the cheapest, and the walk was done there, in the wrong room.
#[test]
fn i11708_a_walk_to_a_furnished_room_or_a_thing_in_it_ends_in_that_room() {
    let table = solid("desk", (0, 0), (585, 385), 735)
        .replace(
            r#""parent": null"#,
            r#""parent": "building", "slot": {"room": "r0c"}"#,
        )
        .replace(r#""world": [0, 0, 0, 0], "#, "");
    let bare: &[String] = &[];
    let furnished = std::slice::from_ref(&table);
    for (what, more, target) in [
        ("the bare room", bare, "building/r0c"),
        ("the room", furnished, "building/r0c"),
        ("its table", furnished, "desk"),
    ] {
        let floor = "building/floor-0";
        // The north room's middle is (500, 3000); the other body is out of the way in the east room.
        let (mut b, live, closed) = bench_on(more, floor, [(500, -500), (7_000, -4_700)]);
        b.closed = Arc::new(closed);
        let walker = live.nodes["walker"];
        let id = Id::new(Scope([0x88; 16]), 41).unwrap();
        let asked = Asked {
            body: walker,
            actor: Actor::Soul(walker),
            ask: Ask::Walk {
                node: live.nodes[target],
                point: None,
                gait: None,
            },
            fallbacks: Vec::new(),
        };
        let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        let ended = until_ended(&mut b, &live.tree, 4_000);
        let (on, at) = b.pose(walker).expect("standing");
        println!("#11708 {what}: {ended:?} at {at:?}");
        assert_eq!(ended, Some((id, Ok(()))), "{what}");
        assert_eq!(on, live.nodes[floor], "{what}");
        // The room is 4.8 m by 5.8 m clear, from z 100 mm.
        let inside = at.z > 100_000 && (at.x - 500_000).abs() < 2_400_000;
        assert!(inside, "{what}, in the north room: {at:?}");
    }
}

/// A deck whose record stands 8 m beside it, as a floor of an imported place has its record at the world's origin. One
/// who stands on it is no way off it and is not turned toward the record; from the ground the distance is to the
/// deck's edge, and that is where one turns.
#[test]
fn a_floor_is_as_far_as_its_nearest_point_never_as_its_record() {
    let deck = r#"{"id": "deck", "def": "core-small@1", "ref": "core-small@1", "parent": null,
        "pose": [-36000, 0, 27000, 0], "world": [-36000, 0, 27000, 0], "scale_ppm": 1000000, "name": "deck",
        "floors": [{"level": 0, "y": 2000,
            "polygon": [[8000, -3000], [14000, -3000], [14000, 3000], [8000, 3000]]}]}"#;
    let more = [deck.to_owned()];
    let ahead = |b: &mut Bodies, live: &import_eden::Import| {
        assert_eq!(until_ended(b, &live.tree, 3), None);
        let pose = b.runner.controller.body(live.nodes["walker"]).unwrap().pose;
        pose.orientation.rotate(Vec3::new(M, 0, 0)).unwrap()
    };

    // On the deck, facing +x, away from its record.
    let (mut b, live, closed) = bench_on(&more, "deck/floor-0", [(9_000, 0), (13_000, 2_000)]);
    let closed = Arc::new(closed);
    b.closed = Arc::clone(&closed);
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let (walker, floor) = (live.nodes["walker"], live.nodes["deck/floor-0"]);
    assert_eq!(b.gap_of(Some(&world), floor, walker), Some(0));
    b.face(Some(&world), walker, floor);
    let kept = ahead(&mut b, &live);
    assert!(kept.x > 999_000, "as it stood: {kept:?}");
    let id = Id::new(Scope([0x88; 16]), 42).unwrap();
    let asked = Asked {
        body: walker,
        actor: Actor::Soul(walker),
        ask: Ask::Walk {
            node: floor,
            point: None,
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    let started = b.start_committed_in(&live.tree, vec![(id, asked)]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    let ended = until_ended(&mut b, &live.tree, 1_000);
    assert_eq!(ended, Some((id, Ok(()))));
    assert_eq!(b.away_of.get(&id), Some(&(floor, 0)), "on it");

    // On the ground 22 m east of the deck's edge and 36 m from its record, facing +x.
    let (mut b, live, closed) = bench_with(&more);
    let world = World {
        tree: &live.tree,
        closed: &closed,
    };
    let (walker, floor) = (live.nodes["walker"], live.nodes["deck/floor-0"]);
    assert_eq!(b.gap_of(Some(&world), floor, walker), Some(22_000));
    b.face(Some(&world), walker, floor);
    let turned = ahead(&mut b, &live);
    assert!(turned.x < -999_900, "to the deck's edge, west: {turned:?}");
}

/// A lawn 24 m square round the ground's middle, and a bench 9 m from it.
fn lawn_and_bench() -> [String; 2] {
    let lawn = r#"{"id": "place", "of": "area", "kind": "test", "name": "a lawn",
        "polygon": [[-12000, -12000], [12000, -12000], [12000, 12000], [-12000, 12000]]}"#;
    [
        lawn.to_owned(),
        solid("bench", (21_500, 0), (900, 400), 450),
    ]
}

/// `body`'s walk to `node`, by intent `id`.
fn walk_to(body: Id, node: Id) -> Asked {
    Asked {
        body,
        actor: Actor::Soul(body),
        ask: Ask::Walk {
            node,
            point: None,
            gait: None,
        },
        fallbacks: Vec::new(),
    }
}

/// #12433: a walk to a lawn sent while the walker is still stepping off its bench goes to the lawn. Before, no way was
/// found from over the bench, where nobody stands, so it was sent to where it was and called done there.
#[test]
fn i12433_a_walk_sent_while_stepping_off_a_seat_ends_on_the_lawn() {
    let (mut b, live, closed) = bench_at(&lawn_and_bench(), [(25_000, 5_000), (28_000, -28_000)]);
    b.closed = Arc::new(closed);
    let n = |name: &str| live.nodes[name];
    let (walker, lawn, bench) = (n("walker"), n("place"), n("bench"));
    let mut place = place_at(bench, n("ground"), (21_500, 0));
    place.place.stand = [0, 800_000];
    b.add_place(place).expect("its place");
    let own = crate::places::footprint(&b.town.tree, bench, n("ground"));
    b.slots.footprint(bench, own);
    let seated = Pose {
        frame: Frame {
            node: bench,
            slot: None,
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let seated = Placed::from([(walker, (seated, Some(Stance::Sit)))]);
    let now = b.runner.now;
    let refused = b.seat_placed(&seated, &HeldFrom::default(), now);
    assert!(refused.is_empty(), "{refused:?}");
    let [rise, walk] = [51, 52].map(|k| Id::new(Scope([0x88; 16]), k).unwrap());
    let mut asked = vec![(
        rise,
        Asked {
            ask: Ask::Rise,
            ..walk_to(walker, lawn)
        },
    )];
    until_ended(&mut b, &live.tree, 4);
    assert_eq!(b.slots.held_by(walker), Some(bench), "seated");
    for _ in 0..200 {
        let said = b.start_committed_in(&live.tree, std::mem::take(&mut asked));
        assert!(said.iter().all(|(_, r)| r.is_ok()), "{said:?}");
        if b.runner.controller.carried(walker) {
            break;
        }
        until_ended(&mut b, &live.tree, 1);
    }
    println!("as the walk is asked: {:?}", b.pose(walker));
    assert!(
        b.runner.controller.carried(walker),
        "it steps off, still over the bench"
    );
    let said = b.start_committed_in(&live.tree, vec![(walk, walk_to(walker, lawn))]);
    assert!(said.iter().all(|(_, r)| r.is_ok()), "{said:?}");
    let end = loop {
        match until_ended(&mut b, &live.tree, 2_000) {
            Some((id, _)) if id == rise => {}
            end => break end,
        }
    };
    println!("ended {end:?}, at {:?}", b.pose(walker));
    assert_eq!(end, Some((walk, Ok(()))));
    assert_eq!(b.away_of.get(&walk), Some(&(lawn, 0)), "on the lawn");
}

/// #12433: whatever a walk to a lawn was sent by, where it ends is read again: short of the lawn with a way on, it goes
/// on, and is done on the lawn.
#[test]
fn i12433_a_walk_that_ended_short_of_a_lawn_goes_on_to_it() {
    let (mut b, live, closed) = bench_at(&lawn_and_bench(), [(25_000, 5_000), (28_000, -28_000)]);
    b.closed = Arc::new(closed);
    let n = |name: &str| live.nodes[name];
    let (walker, lawn) = (n("walker"), n("place"));
    let walk = Id::new(Scope([0x88; 16]), 53).unwrap();
    // Sent to a point a metre on, as one whose way was not found was sent to where it stood.
    let near = Asked {
        ask: Ask::Walk {
            node: n("ground"),
            point: Some(Vec3::new(24_000_000, 0, 5_000_000)),
            gait: None,
        },
        ..walk_to(walker, lawn)
    };
    let said = b.start_committed_in(&live.tree, vec![(walk, near)]);
    assert!(said.iter().all(|(_, r)| r.is_ok()), "{said:?}");
    b.walked_to.insert(walk, (lawn, None));
    let end = until_ended(&mut b, &live.tree, 2_000);
    println!("ended {end:?}, at {:?}", b.pose(walker));
    assert_eq!(end, Some((walk, Ok(()))));
    assert_eq!(b.away_of.get(&walk), Some(&(lawn, 0)), "on the lawn");
}
