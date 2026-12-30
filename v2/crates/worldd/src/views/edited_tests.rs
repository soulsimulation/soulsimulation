//! #8824: a creator's change near a followed body is told to its subscriber, once an edit, bounded, never of a hidden
//! thing, never of a Soul's own act, and the same on a replay.

use std::collections::BTreeMap;

use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest, TransferRec,
};
use replica::encode::{Name, Value, decode};
use replica::ids::{Hash, Id, Purpose, Scope as IdScope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::views::Level;
use replica::world_model::{Audience, End};

use super::{NAMED_MOST, Private};
use crate::views::subscription::{Hub, Kind, Request, Scope};

const M: i64 = 1_000_000;

fn id(n: u64) -> Id {
    Id::new(IdScope([0x88; 16]), n).unwrap()
}
fn pinned(kind: &str) -> Name {
    Name::new(&format!("{kind}@1220{}", "00".repeat(32))).unwrap()
}
fn on(parent: Id, x: i64) -> Pose {
    Pose {
        frame: Frame {
            node: parent,
            slot: None,
        },
        position: Vec3::new(x, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: id(1),
            height: 0,
        },
    }
}
fn create(node: Id, kind: &str, x: i64, audience: Audience) -> Change {
    Change::Create {
        node,
        kind: pinned(kind),
        pose: on(id(1), x),
        audience,
        fields: BTreeMap::new(),
    }
}
fn moved(node: Id, x: i64) -> Change {
    Change::Reparent {
        node,
        from: Frame {
            node: id(1),
            slot: None,
        },
        pose: on(id(1), x),
    }
}

const CREATOR: u64 = 99;

/// The test world: entries numbered in order, a part a tick.
struct World {
    hub: Hub,
    seq: u64,
}

impl World {
    fn new(hub: Hub) -> World {
        World { hub, seq: 0 }
    }
    fn effect(
        &mut self,
        actor: Actor,
        cause: Cause,
        audience: Audience,
        changes: Vec<Change>,
    ) -> Effect {
        self.seq += 1;
        Effect {
            envelope: Envelope {
                sequence: self.seq,
                at: i64::try_from(self.seq).unwrap() * 50_000,
                cause,
                actor,
                audience,
                node: id(1),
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
            events: None,
            rest: Rest::new(),
        }
    }
    fn tick(&mut self, effects: Vec<Effect>) -> Part {
        let header = Hash::of(Purpose::Fixture, b"8824").to_bytes();
        let part = Part::of_effects(header, effects).unwrap();
        self.hub.tick(&part).unwrap();
        part
    }
    /// One edit by the creator under its own cause: an effect for each group of changes, as `sim::edit` writes them.
    fn edit(&mut self, cause: Cause, groups: Vec<(Audience, Vec<Change>)>) -> Part {
        let effects = groups
            .into_iter()
            .map(|(a, cs)| self.effect(Actor::Creator(id(CREATOR)), cause, a, cs))
            .collect();
        self.tick(effects)
    }
    fn body(&mut self, node: Id, x: i64) -> usize {
        let e = self.effect(
            Actor::World,
            Cause::World,
            Audience::Everyone,
            vec![create(node, "souls:body", x, Audience::Everyone)],
        );
        self.tick(vec![e]);
        let s = self
            .hub
            .subscribe(Request {
                scopes: vec![Scope::Follow(node)],
                level: Level::Full,
                budget: 1_000_000,
            })
            .unwrap();
        self.hub.drain(s);
        s
    }
    fn notices(&mut self, s: usize) -> Vec<BTreeMap<u64, Value>> {
        self.notices_of(s, Kind::Edited)
    }
    fn notices_of(&mut self, s: usize, kind: Kind) -> Vec<BTreeMap<u64, Value>> {
        self.hub
            .drain(s)
            .into_iter()
            .filter(|o| o.kind == kind)
            .map(|o| {
                assert!(
                    o.bytes.len() < 512,
                    "a notice is bounded: {} B",
                    o.bytes.len()
                );
                match decode(&o.bytes).unwrap().value {
                    Value::Map(m) => m,
                    v => panic!("a notice is a map: {v:?}"),
                }
            })
            .collect()
    }
}

fn ids(m: &BTreeMap<u64, Value>, k: u64) -> Vec<Id> {
    match m.get(&k) {
        Some(Value::Array(v)) => v
            .iter()
            .map(|x| replica::effects::read_id(x).unwrap())
            .collect(),
        None => Vec::new(),
        v => panic!("{k} is a list: {v:?}"),
    }
}

fn intent(n: u64) -> Cause {
    Cause::Intent(id(1000 + n))
}

#[test]
fn a_resident_is_told_each_move_add_remove_and_undo_and_one_far_off_is_not() {
    let mut w = World::new(Hub::new());
    let (near, far) = (w.body(id(10), 0), w.body(id(11), 80 * M));
    let (table, chair) = (id(20), id(21));
    // Added: a table and a chair 3 m away, one effect (one writer).
    let part = w.edit(
        intent(1),
        vec![(
            Audience::Everyone,
            vec![
                create(table, "n8824:table", 3 * M, Audience::Everyone),
                create(chair, "n8824:chair", 4 * M, Audience::Everyone),
            ],
        )],
    );
    let first = part.effects[0].envelope.sequence;
    let n = w.notices(near);
    assert_eq!(n.len(), 1, "one notice for the edit");
    assert_eq!(n[0][&1], Value::Uint(11));
    assert_eq!(
        n[0][&2],
        Value::Uint(first),
        "named by the edit's first entry"
    );
    assert_eq!(n[0][&3], id(CREATOR).to_value(), "the creator did it");
    assert_eq!(ids(&n[0], 5), vec![table, chair]);
    assert!(ids(&n[0], 4).is_empty() && ids(&n[0], 6).is_empty() && !n[0].contains_key(&7));
    assert!(w.notices(far).is_empty(), "80 m off: not told");
    // Moved: the table to 10 m.
    w.edit(
        intent(2),
        vec![(Audience::Everyone, vec![moved(table, 10 * M)])],
    );
    let n = w.notices(near);
    assert_eq!((n.len(), ids(&n[0], 4)), (1, vec![table]));
    assert!(w.notices(far).is_empty());
    // Removed: the chair, measured where it was.
    let removal = w.edit(
        intent(3),
        vec![(Audience::Everyone, vec![Change::Remove { node: chair }])],
    );
    let n = w.notices(near);
    assert_eq!((n.len(), ids(&n[0], 6)), (1, vec![chair]));
    // Undone: the chair again, under the removal's first sequence, as `sim::edit::undo` writes it.
    let undo = Cause::Effect(removal.effects[0].envelope.sequence);
    w.edit(
        undo,
        vec![(
            Audience::Everyone,
            vec![create(chair, "n8824:chair", 4 * M, Audience::Everyone)],
        )],
    );
    let n = w.notices(near);
    assert_eq!((n.len(), ids(&n[0], 5)), (1, vec![chair]));
    assert!(w.notices(far).is_empty());
    // A thing moved from beside the far body to beside the near one tells both: where it was and where it went.
    let crate_ = id(22);
    w.edit(
        intent(4),
        vec![(
            Audience::Everyone,
            vec![create(crate_, "n8824:crate", 79 * M, Audience::Everyone)],
        )],
    );
    assert_eq!(w.notices(far).len(), 1);
    assert!(w.notices(near).is_empty());
    w.edit(
        intent(5),
        vec![(Audience::Everyone, vec![moved(crate_, 2 * M)])],
    );
    assert_eq!(w.notices(near).len(), 1);
    assert_eq!(w.notices(far).len(), 1, "the far body saw it leave");
}

#[test]
fn a_private_thing_and_one_in_a_closed_container_are_neither_named_nor_counted() {
    let json = replica::rules::json::parse(
        r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
    )
    .unwrap();
    let mut hub = Hub::new();
    hub.closed(&crate::closed::Closed::of(&[(
        "n8824:chest".to_owned(),
        json,
    )]));
    let mut w = World::new(hub);
    let near = w.body(id(10), 0);
    let chest = id(30);
    w.edit(
        intent(1),
        vec![(
            Audience::Everyone,
            vec![create(chest, "n8824:chest", 2 * M, Audience::Everyone)],
        )],
    );
    assert_eq!(w.notices(near).len(), 1, "the chest itself is in the open");
    // A coin put in the chest, by the chest's own effect (a place is written by its parent).
    let coin = Change::Create {
        node: id(31),
        kind: pinned("n8824:coin"),
        pose: on(chest, 0),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let private = id(40);
    w.edit(
        intent(2),
        vec![
            (Audience::Everyone, vec![coin]),
            (
                Audience::Of(id(77)),
                vec![create(id(32), "n8824:note", 2 * M, Audience::Of(id(77)))],
            ),
        ],
    );
    assert!(
        w.notices(near).is_empty(),
        "nothing told: neither is named, neither is counted"
    );
    // Eighteen open things beside five private ones and five put in the chest, in one edit: sixteen named, and the
    // count is of the open ones alone (R96: field 7 never counts a hidden thing).
    let open: Vec<Id> = (0..18).map(|i| id(200 + i)).collect();
    let mut groups: Vec<(Audience, Vec<Change>)> = (0..5)
        .map(|i| {
            (
                Audience::Of(private),
                vec![create(
                    id(300 + i),
                    "n8824:note",
                    2 * M,
                    Audience::Of(private),
                )],
            )
        })
        .collect();
    groups.push((
        Audience::Everyone,
        (0..5)
            .map(|i| Change::Create {
                node: id(400 + i),
                kind: pinned("n8824:coin"),
                pose: on(chest, 0),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            })
            .collect(),
    ));
    groups.push((
        Audience::Everyone,
        open.iter()
            .map(|t| create(*t, "n8824:light", 2 * M, Audience::Everyone))
            .collect(),
    ));
    w.edit(intent(3), groups);
    let n = w.notices(near);
    assert_eq!(n.len(), 1);
    assert_eq!(
        ids(&n[0], 5),
        open[..NAMED_MOST].to_vec(),
        "only open things named"
    );
    assert_eq!(
        n[0][&7],
        Value::Uint(2),
        "the two open ones past sixteen, no hidden one"
    );
}

#[test]
fn forty_things_in_one_edit_are_one_bounded_notice_with_a_count_of_the_rest() {
    let mut w = World::new(Hub::new());
    let near = w.body(id(10), 0);
    let things: Vec<Id> = (0..40).map(|i| id(100 + i)).collect();
    w.edit(
        intent(1),
        vec![(
            Audience::Everyone,
            things
                .iter()
                .map(|t| create(*t, "n8824:stone", 2 * M, Audience::Everyone))
                .collect(),
        )],
    );
    w.notices(near);
    // Moved one by one: forty entries, as `sim::edit` writes moves (each by its own node), one edit.
    let part = w.edit(
        intent(2),
        things
            .iter()
            .map(|t| (Audience::Everyone, vec![moved(*t, 3 * M)]))
            .collect(),
    );
    assert_eq!(part.effects.len(), 40);
    let n = w.notices(near);
    assert_eq!(n.len(), 1, "one notice for one edit of forty entries");
    assert_eq!(
        ids(&n[0], 4),
        things[..NAMED_MOST].to_vec(),
        "the first, in log order"
    );
    assert_eq!(
        n[0][&7],
        Value::Uint(40 - NAMED_MOST as u64),
        "the rest counted"
    );
}

#[test]
fn a_souls_own_act_tells_nothing_and_a_replay_tells_the_same() {
    let run = || {
        let mut w = World::new(Hub::new());
        let near = w.body(id(10), 0);
        let thing = id(20);
        w.edit(
            intent(1),
            vec![(
                Audience::Everyone,
                vec![create(thing, "n8824:box", 2 * M, Audience::Everyone)],
            )],
        );
        // A Soul moves the same thing: no notice.
        let e = w.effect(
            Actor::Soul(id(50)),
            intent(9),
            Audience::Everyone,
            vec![moved(thing, 3 * M)],
        );
        w.tick(vec![e]);
        w.edit(
            intent(2),
            vec![(Audience::Everyone, vec![Change::Remove { node: thing }])],
        );
        let out: Vec<Vec<u8>> = w
            .hub
            .drain(near)
            .into_iter()
            .filter(|o| o.kind == Kind::Edited)
            .map(|o| o.bytes.to_vec())
            .collect();
        out
    };
    let a = run();
    assert_eq!(a.len(), 2, "the place and the removal, not the Soul's move");
    assert_eq!(a, run(), "the same bytes on a replay");
}

#[test]
fn a_public_thing_in_a_private_room_is_not_told_nor_is_the_room_near() {
    let mut w = World::new(Hub::new());
    let near = w.body(id(10), 0);
    // A private room 5 m off, as the world holds it (its audience is another's).
    let room = id(50);
    let e = w.effect(
        Actor::World,
        Cause::World,
        Audience::Of(id(77)),
        vec![create(room, "n8824:room", 5 * M, Audience::Of(id(77)))],
    );
    w.tick(vec![e]);
    // A public light placed in it, moved in it and removed: written by the room (a place) and by the light itself.
    let light = Change::Create {
        node: id(51),
        kind: pinned("n8824:light"),
        pose: on(room, M),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    w.edit(intent(1), vec![(Audience::Everyone, vec![light])]);
    let mv = Change::Reparent {
        node: id(51),
        from: Frame {
            node: room,
            slot: None,
        },
        pose: on(room, 2 * M),
    };
    w.edit(intent(2), vec![(Audience::Everyone, vec![mv])]);
    w.edit(
        intent(3),
        vec![(Audience::Everyone, vec![Change::Remove { node: id(51) }])],
    );
    assert!(
        w.notices(near).is_empty(),
        "no notice tells of the private room"
    );
}

/// The world's own entry of transfer record `t`.
fn transfer(w: &mut World, t: TransferRec) -> Effect {
    let mut e = w.effect(Actor::World, Cause::World, Audience::Everyone, Vec::new());
    e.body = Body::Transfer(t);
    e
}

/// `node` leaves for `x` on node `to`, by transfer `t`.
fn leave(t: Id, node: Id, to: Id, x: i64) -> TransferRec {
    TransferRec::Leave {
        transfer: t,
        node,
        lineage: IdScope([0x88; 16]),
        zone: id(1),
        pose: on(to, x),
    }
}

/// #9105: a refused arrival puts a thing back where it was. One that left a private room is under it again, so a
/// creator's removal of it is not told; one that would have gone into the room is in the open again, and is.
#[test]
fn a_thing_whose_arrival_was_refused_is_private_again_only_where_it_was() {
    let mut w = World::new(Hub::new());
    let near = w.body(id(10), 0);
    let (room, light, chair) = (id(50), id(51), id(52));
    let made = |node, kind: &str, parent, audience| Change::Create {
        node,
        kind: pinned(kind),
        pose: on(parent, 3 * M),
        audience,
        fields: BTreeMap::new(),
    };
    let private = Audience::Of(id(77));
    for (audience, change) in [
        (private, made(room, "n8824:room", id(1), private)),
        (
            Audience::Everyone,
            made(light, "n8824:light", room, Audience::Everyone),
        ),
        (
            Audience::Everyone,
            made(chair, "n8824:chair", id(1), Audience::Everyone),
        ),
    ] {
        let e = w.effect(Actor::World, Cause::World, audience, vec![change]);
        w.tick(vec![e]);
    }
    for (t, node, to) in [(id(60), light, id(1)), (id(61), chair, room)] {
        let out = transfer(&mut w, leave(t, node, to, 4 * M));
        w.tick(vec![out]);
        let back = TransferRec::Return {
            transfer: t,
            reason: Name::new("n9105:full").unwrap(),
        };
        let back = transfer(&mut w, back);
        w.tick(vec![back]);
    }
    assert!(w.notices(near).is_empty(), "no creator has done anything");
    let mut removed = |n: u64, node: Id| {
        w.edit(
            intent(n),
            vec![(Audience::Everyone, vec![Change::Remove { node }])],
        );
        w.notices(near)
            .iter()
            .flat_map(|m| ids(m, 6))
            .collect::<Vec<_>>()
    };
    assert_eq!(removed(1, light), vec![], "back in the private room");
    assert_eq!(removed(2, chair), vec![chair], "back in the open");
}

/// #9105: a departure the other zone confirms frees what is kept of the thing and of all it holds.
#[test]
fn a_confirmed_departure_lets_go_of_the_subtree() {
    let mut w = World::new(Hub::new());
    let (cart, crate_, jar, t) = (id(50), id(51), id(52), id(60));
    let private = Audience::Of(id(77));
    let made = |node, parent, audience| Change::Create {
        node,
        kind: pinned("n8824:thing"),
        pose: on(parent, M),
        audience,
        fields: BTreeMap::new(),
    };
    let mut p = Private::default();
    let e = w.effect(
        Actor::World,
        Cause::World,
        Audience::Everyone,
        vec![
            made(cart, id(1), Audience::Everyone),
            made(crate_, cart, Audience::Everyone),
            made(jar, crate_, private),
        ],
    );
    p.apply(&e);
    p.apply(&transfer(&mut w, leave(t, cart, id(2), M)));
    assert!(p.hides(jar) && p.parent.len() == 3, "in flight, kept");
    p.apply(&transfer(&mut w, TransferRec::Settle { transfer: t }));
    assert!(
        p.private.is_empty()
            && p.parent.is_empty()
            && p.children.is_empty()
            && p.transfers.is_empty(),
        "nothing kept of it"
    );
}

#[test]
fn a_thing_changed_twice_in_one_edit_is_named_and_counted_once() {
    let mut w = World::new(Hub::new());
    let near = w.body(id(10), 0);
    let (a, b) = (id(20), id(21));
    w.edit(
        intent(1),
        vec![(
            Audience::Everyone,
            vec![create(b, "n8824:chair", 3 * M, Audience::Everyone)],
        )],
    );
    w.notices(near);
    // One edit: a placed and then moved, b moved twice.
    w.edit(
        intent(2),
        vec![
            (
                Audience::Everyone,
                vec![create(a, "n8824:table", 3 * M, Audience::Everyone)],
            ),
            (Audience::Everyone, vec![moved(a, 4 * M)]),
            (Audience::Everyone, vec![moved(b, 5 * M)]),
            (Audience::Everyone, vec![moved(b, 6 * M)]),
        ],
    );
    let n = w.notices(near);
    assert_eq!(n.len(), 1);
    assert_eq!((ids(&n[0], 5), ids(&n[0], 4)), (vec![a], vec![b]));
    assert!(!n[0].contains_key(&7));
    // Placed and removed in one edit: nothing to tell.
    w.edit(
        intent(3),
        vec![
            (
                Audience::Everyone,
                vec![create(id(22), "n8824:stone", 3 * M, Audience::Everyone)],
            ),
            (Audience::Everyone, vec![Change::Remove { node: id(22) }]),
        ],
    );
    assert!(w.notices(near).is_empty());
}

#[test]
fn a_body_on_another_floor_within_reach_is_not_told() {
    let mut w = World::new(Hub::new());
    // Body 11 stands on another surface (an upper floor) right above the change.
    let near = w.body(id(10), 0);
    let e = w.effect(
        Actor::World,
        Cause::World,
        Audience::Everyone,
        vec![Change::Create {
            node: id(11),
            kind: pinned("souls:body"),
            pose: Pose {
                support: Support::Surface {
                    surface: id(2),
                    height: 0,
                },
                ..on(id(2), 3 * M)
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }],
    );
    w.tick(vec![e]);
    let upstairs = w
        .hub
        .subscribe(Request {
            scopes: vec![Scope::Follow(id(11))],
            level: Level::Full,
            budget: 1_000_000,
        })
        .unwrap();
    w.hub.drain(upstairs);
    w.edit(
        intent(1),
        vec![(
            Audience::Everyone,
            vec![create(id(20), "n8824:table", 3 * M, Audience::Everyone)],
        )],
    );
    assert_eq!(w.notices(near).len(), 1);
    assert!(w.notices(upstairs).is_empty(), "another floor: not told");
}

/// #11585: a Soul's body that a creator moves, or takes out of the world, is addressed that entry, at every level, and
/// nobody else is; not one turned round where it stands, nor one that somebody else moves.
#[test]
fn a_soul_is_told_when_a_creator_moves_its_body_or_takes_it_out() {
    let mut w = World::new(Hub::new());
    let (a, b) = (w.body(id(10), 0), w.body(id(11), M));
    let of = |n: u64| Change::Link {
        link: id(30 + n),
        ty: Name::new("souls:body-of").unwrap(),
        ends: [id(10 + n), id(40 + n)],
        owner: End::First,
        audience: Audience::Everyone,
    };
    let e = w.effect(
        Actor::World,
        Cause::World,
        Audience::Everyone,
        vec![of(0), of(1)],
    );
    w.tick(vec![e]);
    let far = {
        let r = Request {
            scopes: vec![Scope::Follow(id(10))],
            level: Level::Counts,
            budget: 1_000_000,
        };
        w.hub.subscribe(r).unwrap()
    };
    // The sequence (field 1) of each entry addressed to it.
    let told = |w: &mut World| {
        [a, b, far].map(|s| {
            w.notices_of(s, Kind::Addressed)
                .iter()
                .map(|m| {
                    let Some(Value::Bytes(e)) = m.get(&2) else {
                        panic!("an entry")
                    };
                    match decode(e).unwrap().value {
                        Value::Map(e) => match e.get(&1) {
                            Some(Value::Uint(n)) => *n,
                            v => panic!("a sequence: {v:?}"),
                        },
                        v => panic!("an entry is a map: {v:?}"),
                    }
                })
                .collect::<Vec<_>>()
        })
    };
    told(&mut w);
    let everyone = |c: Change| vec![(Audience::Everyone, vec![c])];
    // Moved 5 m: told once, by the entry that did it.
    w.edit(intent(1), everyone(moved(id(10), 5 * M)));
    let n = w.seq;
    assert_eq!(told(&mut w), [vec![n], vec![], vec![n]]);
    // Written again where it is, and moved by itself: nothing.
    w.edit(intent(2), everyone(moved(id(10), 5 * M)));
    let own = vec![moved(id(10), 6 * M)];
    let e = w.effect(Actor::Soul(id(40)), intent(3), Audience::Everyone, own);
    w.tick(vec![e]);
    assert_eq!(told(&mut w), [const { Vec::<u64>::new() }; 3]);
    // Taken out, its link let go before it in the same edit.
    w.edit(
        intent(4),
        vec![
            (Audience::Everyone, vec![Change::Unlink { link: id(30) }]),
            (Audience::Everyone, vec![Change::Remove { node: id(10) }]),
        ],
    );
    let n = w.seq;
    assert_eq!(told(&mut w), [vec![n], vec![], vec![n]]);
}

/// #11585: a world that starts again reads its log from the last checkpoint on, also the entry that moved a body. Its
/// Soul heard it before, so a client that comes back is told nothing; one that asks for what it missed since then is
/// told it once; and what a creator does after the start is told as ever, once.
#[test]
fn a_start_does_not_tell_a_soul_twice_what_a_creator_did_to_its_body() {
    let follows = |w: &mut World| {
        let r = Request {
            scopes: vec![Scope::Follow(id(10))],
            level: Level::Full,
            budget: 1_000_000,
        };
        w.hub.subscribe(r).unwrap()
    };
    let everyone = |c: Change| vec![(Audience::Everyone, vec![c])];
    // Twenty entries to a second.
    let second = |w: &World| i64::try_from(w.seq).unwrap() / 20;
    let mut w = World::new(Hub::new());
    let mut log = Vec::new();
    let link = Change::Link {
        link: id(30),
        ty: Name::new("souls:body-of").unwrap(),
        ends: [id(10), id(40)],
        owner: End::First,
        audience: Audience::Everyone,
    };
    for c in [create(id(10), "souls:body", 0, Audience::Everyone), link] {
        let e = w.effect(Actor::World, Cause::World, Audience::Everyone, vec![c]);
        log.push(w.tick(vec![e]));
    }
    let s = follows(&mut w);
    w.seq += 60;
    log.push(w.edit(intent(1), everyone(moved(id(10), 5 * M))));
    let at = second(&w);
    assert_eq!(w.notices_of(s, Kind::Addressed).len(), 1, "told as it was");
    w.seq += 60;
    let own = vec![moved(id(10), 6 * M)];
    let e = w.effect(Actor::Soul(id(40)), intent(2), Audience::Everyone, own);
    log.push(w.tick(vec![e]));
    let last = second(&w);

    let mut w = World {
        hub: Hub::new(),
        seq: w.seq,
    };
    for part in &log {
        w.hub.tick(part).unwrap();
    }
    w.hub.log_ends();
    let s = follows(&mut w);
    w.seq += 20;
    let e = w.effect(
        Actor::World,
        Cause::World,
        Audience::Everyone,
        vec![create(id(20), "eden:chair", 50 * M, Audience::Everyone)],
    );
    w.tick(vec![e]);
    assert!(w.notices_of(s, Kind::Addressed).is_empty(), "told twice");
    // Asked for from the second it was, and from the last one heard.
    for (since, times) in [(at, 1), (last, 0)] {
        let missed = follows(&mut w);
        w.hub.again(missed, since).unwrap();
        let got = w.notices_of(missed, Kind::Addressed).len();
        assert_eq!(got, times, "asked for from second {since}");
        w.hub.unsubscribe(missed);
    }
    w.seq += 20;
    w.edit(intent(3), everyone(moved(id(10), 9 * M)));
    assert_eq!(w.notices_of(s, Kind::Addressed).len(), 1, "after the start");
}
