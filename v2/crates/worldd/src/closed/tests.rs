use super::*;
use replica::effects::{
    Cause, ChangeRec, Effect, Envelope, FIXTURE_HEADER, FIXTURES, Header, Rest, fixture_bytes,
};
use replica::encode::Name;
use replica::ids::Scope;
use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Vec3};
use replica::world_model::{Audience, End, show};

/// The fixture's generic container, made closed here: any enclosed place a body may stand in (a wardrobe, a tent).
const BOX: &str =
    "souls:crate@122090fbc4c3f786f2765b16b6014480381b4618c4ff6a429d4873ef92cf68440426";
const BODY: &str =
    "souls:body@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb2";
const THING: &str =
    "souls:key@1220781d89e0ae5ff74f79e61f020201f2128268af10ffa77355868f6c8497442ae1";

fn header() -> Header {
    Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
}

fn pose(frame: Id, slot: Option<u64>) -> Pose {
    Pose {
        frame: Frame { node: frame, slot },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: match slot {
            Some(_) => Support::Slot,
            None => Support::Surface {
                surface: frame,
                height: 0,
            },
        },
    }
}

fn entry(node: Id, body: Body) -> Effect {
    Effect {
        envelope: Envelope {
            sequence: 0,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    }
}

fn changes(node: Id, cs: Vec<Change>) -> Effect {
    entry(
        node,
        Body::Changes(
            cs.into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        ),
    )
}

/// A part of `effects` numbered on from `first`.
fn part(h: &Header, first: u64, effects: Vec<Effect>) -> Part {
    let mut effects = effects;
    for (i, e) in effects.iter_mut().enumerate() {
        e.envelope.sequence = first + i as u64;
    }
    let v = Value::Map(
        [
            (1, Value::Bytes(h.hash().to_bytes())),
            (
                2,
                Value::Array(effects.iter().map(Effect::to_value).collect()),
            ),
        ]
        .into(),
    );
    Part::read(&encode(&v).unwrap()).unwrap()
}

#[test]
/// #7375: a body in a closed thing's place, handed in by the world (not by its Soul), is withheld from every other
/// Soul and the public, never from its own Soul; a thing in the same container stays withheld from that Soul. The
/// view tier's rule names the body, so its own Soul is told of the hand-off as well.
fn a_body_hidden_in_a_closed_place_is_withheld_from_all_but_its_own_soul() {
    let h = header();
    let root = h
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap()
        .clone();
    let mut tree = Tree::start(h.zone, root);
    let base = Part::read(
        &fixture_bytes(FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1).unwrap(),
    )
    .unwrap();
    tree.apply(&h, &base).unwrap();
    let id = |n: u64| Id::new(h.zone.scope(), 7_375_000 + n).unwrap();
    let (place, body, thing, link) = (id(1), id(2), id(3), id(4));
    let to_thing = id(6);
    let (hider, seeker) = (
        Id::new(Scope([9; 16]), 1).unwrap(),
        Id::new(Scope([9; 16]), 2).unwrap(),
    );
    let create = |node, kind: &str, pose| Change::Create {
        node,
        kind: Name::new(kind).unwrap(),
        pose,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let zone = h.zone;
    tree.apply(
        &h,
        &part(
            &h,
            tree.next(),
            vec![changes(
                zone,
                vec![
                    create(place, BOX, pose(zone, None)),
                    create(body, BODY, pose(zone, None)),
                    create(thing, THING, pose(place, Some(1))),
                    Change::Link {
                        link,
                        ty: Name::new("souls:body-of").unwrap(),
                        ends: [body, hider],
                        owner: End::First,
                        audience: Audience::Everyone,
                    },
                    Change::Link {
                        link: to_thing,
                        ty: Name::new("souls:owns").unwrap(),
                        ends: [zone, thing],
                        owner: End::First,
                        audience: Audience::Everyone,
                    },
                ],
            )],
        ),
    )
    .unwrap();
    let entry_json = replica::rules::json::parse(
        r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
    )
    .unwrap();
    let closed = Closed::of(&[("souls:crate".to_owned(), entry_json)]);
    let mut inside = Inside::new(&closed);
    inside.seed(&tree);
    let w = Withhold::new(closed.clone());
    let soul = |s| Some(Actor::Soul(s));
    assert!(
        !w.withheld(&tree, soul(seeker), body),
        "a body standing free is seen"
    );
    // #9480: whether a step done on `on`, given `with`, names what is kept from the Soul.
    let named = |tree: &Tree, on: Id, with: Id, s: Id| {
        let name = |n: &str| Name::new(n).unwrap();
        let args = BTreeMap::from([(name("to"), replica::intents::StepArg::Thing(with))]);
        let (act, this) = (name("give"), on);
        let step = replica::intents::NextStep::Act { act, this, args };
        closed.step_names_hidden(tree, &step, s)
    };
    assert!(!named(&tree, place, body, seeker), "one standing free");
    // #9344: who an answer names, and to whom: in the open, to all.
    let told = |tree: &Tree, to| closed.tells_of(tree, body, to);
    assert!(
        told(&tree, Some(seeker)) && told(&tree, None),
        "in the open"
    );
    for (access, says) in [(2, "private to its Soul"), (1, "public")] {
        let mut marked = tree.frozen();
        let set = |field, to| Change::Set {
            node: body,
            field,
            to,
            by: None,
        };
        let marks = vec![
            set(replica::who_may::F_OWNER, hider.to_value()),
            set(replica::who_may::F_ACCESS, Value::Uint(access)),
        ];
        let at = marked.next();
        marked
            .apply(&h, &part(&h, at, vec![changes(body, marks)]))
            .unwrap();
        assert!(told(&marked, Some(seeker)), "{says}: a mark hides nobody");
        assert_eq!(told(&marked, None), access == 1, "{says}, to all");
        assert!(told(&marked, Some(hider)), "{says}, to itself");
    }
    // One whose audience is its own Soul's.
    let mut apart = tree.frozen();
    let lone = id(7);
    let mut made = create(lone, BODY, pose(zone, None));
    if let Change::Create { audience, .. } = &mut made {
        *audience = Audience::Of(hider);
    }
    let mut own = changes(zone, vec![made]);
    own.envelope.audience = Audience::Of(hider);
    let at = apart.next();
    apart.apply(&h, &part(&h, at, vec![own])).unwrap();
    for (to, says) in [(Some(hider), true), (Some(seeker), false), (None, false)] {
        assert_eq!(closed.tells_of(&apart, lone, to), says, "{to:?}");
    }
    // The world's hand-off of the body into the box's place: a leave and an arrive, the world's entries.
    let transfer = id(5);
    let leave = entry(
        body,
        Body::Transfer(TransferRec::Leave {
            transfer,
            node: body,
            lineage: h.lineage,
            zone,
            pose: pose(place, Some(2)),
        }),
    );
    let arrive = entry(
        place,
        Body::Transfer(TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        }),
    );
    assert_eq!(inside.apply_about(&leave), Some(vec![body]));
    // #8938: a link to a thing inside as the world was built was never told, and neither is its end.
    let ended = changes(zone, vec![Change::Unlink { link: to_thing }]);
    assert_eq!(inside.apply_about(&ended), Some(vec![thing]));
    assert_eq!(inside.apply_about(&ended), None, "let go of");
    assert_eq!(
        inside.apply_about(&arrive),
        Some(vec![body]),
        "the arrive names the body its leave moved"
    );
    let first = tree.next();
    tree.apply(&h, &part(&h, first, vec![leave, arrive]))
        .unwrap();
    let in_place = tree.node(tree.handle(body).unwrap()).unwrap().parent();
    assert_eq!(
        in_place,
        Some(place),
        "the body is the closed thing's child"
    );
    assert!(closed.hides(&tree, body), "kept from the public");
    assert!(!told(&tree, Some(seeker)) && !told(&tree, None), "#9344");
    assert!(told(&tree, Some(hider)), "#9344: its own body is");
    for (on, with) in [(place, body), (body, place), (place, thing)] {
        assert!(named(&tree, on, with, seeker), "#9480: never named");
    }
    assert!(!named(&tree, place, body, hider), "its own body is");
    assert!(named(&tree, body, thing, hider), "what the box holds not");
    assert!(w.withheld(&tree, None, body), "kept from nobody's ask");
    assert!(
        w.withheld(&tree, soul(seeker), body),
        "kept from another Soul"
    );
    assert!(
        !w.withheld(&tree, soul(hider), body),
        "never from its own Soul"
    );
    assert!(
        w.withheld(&tree, soul(hider), thing),
        "what else the box holds stays the box's audience's"
    );
    let motion = changes(
        body,
        vec![Change::Motion(HandOff {
            node: body,
            at: 0,
            from: Owner::Mover,
            to: Owner::Mover,
            pose: pose(place, Some(2)),
            linear: Vec3::ZERO,
            angular: Vec3::ZERO,
        })],
    );
    assert_eq!(inside.apply_about(&motion), Some(vec![body]));
    let elsewhere = changes(zone, vec![Change::Unlink { link: id(99) }]);
    assert_eq!(
        inside.apply_about(&elsewhere),
        None,
        "nothing hidden touched"
    );
}

#[test]
/// #7471: a subtree that arrives from another zone into a closed container (its creates carried) is hidden at any
/// depth; one that leaves for another zone and settles there is let go of, with everything under it.
fn an_arrival_from_another_zone_is_hidden_and_a_settled_one_let_go() {
    let id = |n| Id::new(Scope([0x71; 16]), n).unwrap();
    let (room, crate_, bag, ring) = (id(1), id(2), id(3), id(4));
    let entry_json = replica::rules::json::parse(
        r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
    )
    .unwrap();
    let mut inside = Inside::new(&Closed::of(&[("souls:crate".to_owned(), entry_json)]));
    let create = |node: Id, kind: &str, parent: Id| ChangeRec {
        change: Change::Create {
            node,
            kind: Name::new(kind).unwrap(),
            pose: pose(parent, None),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        },
        rest: Rest::new(),
    };
    assert_eq!(
        inside.apply_about(&changes(room, vec![create(crate_, BOX, room).change])),
        None
    );
    let arrive = entry(
        crate_,
        Body::Transfer(TransferRec::Arrive {
            transfer: id(9),
            carried: vec![create(bag, THING, crate_), create(ring, THING, bag)],
        }),
    );
    assert_eq!(inside.apply_about(&arrive), Some(vec![bag, ring, bag]));
    let set = |node| {
        changes(
            node,
            vec![Change::Set {
                node,
                field: 40,
                to: Value::Uint(1),
                by: None,
            }],
        )
    };
    assert_eq!(inside.apply_about(&set(ring)), Some(vec![ring, bag]));
    // The bag leaves for another zone and settles there: nothing of it is kept.
    let h = header();
    let leave = entry(
        bag,
        Body::Transfer(TransferRec::Leave {
            transfer: id(10),
            node: bag,
            lineage: h.lineage,
            zone: id(50),
            pose: pose(id(51), None),
        }),
    );
    assert_eq!(inside.apply_about(&leave), None, "taken out: seen as usual");
    let settle = entry(
        bag,
        Body::Transfer(TransferRec::Settle { transfer: id(10) }),
    );
    assert_eq!(inside.apply_about(&settle), None);
    assert!(!inside.parent.contains_key(&bag) && !inside.parent.contains_key(&ring));
    assert!(!inside.children.contains_key(&bag) && !inside.children.contains_key(&id(51)));
    assert!(inside.transfers.is_empty());
}

#[test]
/// #8861: an entry that changes nothing inside, but is at a thing inside (an event said there) or links to one, is
/// about that thing; one at the container itself or linking two things in the open is not.
fn an_entry_at_a_thing_inside_or_linking_to_one_is_about_it() {
    let id = |n| Id::new(Scope([0x86; 16]), n).unwrap();
    let (room, crate_, key, other) = (id(1), id(2), id(3), id(4));
    let entry_json = replica::rules::json::parse(
        r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
    )
    .unwrap();
    let mut inside = Inside::new(&Closed::of(&[("souls:crate".to_owned(), entry_json)]));
    let create = |node: Id, kind: &str, parent: Id| Change::Create {
        node,
        kind: Name::new(kind).unwrap(),
        pose: pose(parent, None),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let made = changes(
        room,
        vec![create(crate_, BOX, room), create(other, THING, room)],
    );
    assert_eq!(inside.apply_about(&made), None);
    assert_eq!(
        inside.apply_about(&changes(crate_, vec![create(key, THING, crate_)])),
        Some(vec![key])
    );
    let link = |ends: [Id; 2]| Change::Link {
        link: id(9),
        ty: Name::new("souls:owns").unwrap(),
        ends,
        owner: End::First,
        audience: Audience::Everyone,
    };
    let unlink = |at| changes(at, vec![Change::Unlink { link: id(9) }]);
    assert_eq!(inside.apply_about(&unlink(key)), Some(vec![key]), "at it");
    assert_eq!(
        inside.apply_about(&unlink(crate_)),
        None,
        "at its container"
    );
    assert_eq!(
        inside.apply_about(&changes(room, vec![link([other, key])])),
        Some(vec![key]),
        "a link to it"
    );
    assert_eq!(
        inside.apply_about(&changes(room, vec![link([other, crate_])])),
        None,
        "a link to its container"
    );
    // #8938: the end of the link nobody was told of is not told, though the entry is at a node in the open and
    // names only the link; a link's end that was told is.
    assert_eq!(
        inside.apply_about(&unlink(room)),
        Some(vec![key]),
        "its end"
    );
    assert_eq!(inside.apply_about(&unlink(room)), None, "known no more");
    // One made while the key was inside, after the key is taken out and put back: kept again.
    let h = header();
    let moved = |transfer, to| {
        entry(
            key,
            Body::Transfer(TransferRec::Leave {
                transfer: id(transfer),
                node: key,
                lineage: h.lineage,
                zone: room,
                pose: pose(to, None),
            }),
        )
    };
    let hidden = changes(room, vec![link([other, key])]);
    assert!(inside.apply(&hidden));
    assert_eq!(inside.apply_about(&moved(10, room)), None, "taken out");
    assert_eq!(inside.apply_about(&moved(11, crate_)), Some(vec![key]));
    assert_eq!(inside.apply_about(&unlink(room)), Some(vec![key]));
    // Ended after the key is taken out: the public's state has had it since then, so its end is told.
    assert!(inside.apply(&hidden));
    assert_eq!(inside.apply_about(&moved(12, room)), None, "taken out");
    assert_eq!(inside.apply_about(&unlink(room)), None);
    // One whose end is removed goes with it.
    assert_eq!(inside.apply_about(&moved(13, crate_)), Some(vec![key]));
    assert!(inside.apply(&hidden));
    assert!(inside.apply(&changes(key, vec![Change::Remove { node: key }])));
    assert!(inside.unseen.is_empty());
    assert_eq!(inside.apply_about(&unlink(room)), None);
}

/// A tree and the log's reader fed the same parts, for the one audience rule asked of each (#8937).
struct Both {
    h: Header,
    tree: Tree,
    closed: Closed,
    inside: Inside,
}

impl Both {
    /// A world whose crates show their contents to their `souls:opener` links and whose keys, closed too, to
    /// their owners.
    fn new() -> Both {
        let h = header();
        let root = h
            .kinds
            .iter()
            .find(|k| k.as_str().starts_with("souls:place@"));
        let mut tree = Tree::start(h.zone, root.unwrap().clone());
        let base = FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1;
        tree.apply(&h, &Part::read(&fixture_bytes(base).unwrap()).unwrap())
            .unwrap();
        let rule = |r: &str| {
            let json = format!(r#"{{"closed": {{"audience": {r}, "fields": []}}}}"#);
            replica::rules::json::parse(&json).unwrap()
        };
        let closed = Closed::of(&[
            (
                "souls:crate".to_owned(),
                rule(r#"{"rule": "linked", "link": "opener"}"#),
            ),
            ("souls:key".to_owned(), rule(r#"{"rule": "owner"}"#)),
        ]);
        let mut inside = Inside::new(&closed);
        inside.seed(&tree);
        Both {
            h,
            tree,
            closed,
            inside,
        }
    }

    /// One part of `effects`, to the tree and, entry by entry, to the log's reader.
    fn apply(&mut self, effects: Vec<Effect>) -> Part {
        let p = part(&self.h, self.tree.next(), effects);
        for e in &p.effects {
            self.inside.apply(e);
        }
        self.tree.apply(&self.h, &p).unwrap();
        p
    }

    /// The tree's answer and the log reader's to [`Closed::hides_from`] are the same for every pair of `ids`, and
    /// so is the answer of a reader begun from the tree as it stands (a world resumed).
    fn agree(&self, ids: &[Id], when: &str) {
        let mut seeded = Inside::new(&self.closed);
        seeded.seed(&self.tree);
        for &node in ids {
            for &body in ids {
                let want = self.closed.hides_from(&self.tree, node, body);
                let pair = format!("{when}: {} from {}", show(node), show(body));
                assert_eq!(self.inside.hides_from(node, body), want, "{pair}");
                assert_eq!(seeded.hides_from(node, body), want, "{pair}, seeded");
                let soul = soul_of(&self.tree, body);
                let shown = self.closed.hides(&self.tree, node) && !want;
                assert_eq!(self.inside.shows_to(node, soul), shown, "{pair}, shown");
            }
        }
    }
}

fn make(node: Id, kind: &str, pose: Pose) -> Change {
    Change::Create {
        node,
        kind: Name::new(kind).unwrap(),
        pose,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

fn link(link: Id, ty: &str, ends: [Id; 2]) -> Change {
    Change::Link {
        link,
        ty: Name::new(ty).unwrap(),
        ends,
        owner: End::First,
        audience: Audience::Everyone,
    }
}

/// The world's hand-off of `node` to `to`: its leave and its arrive.
fn hand(h: &Header, transfer: Id, node: Id, to: Pose) -> Vec<Effect> {
    let leave = TransferRec::Leave {
        transfer,
        node,
        lineage: h.lineage,
        zone: h.zone,
        pose: to,
    };
    let arrive = TransferRec::Arrive {
        transfer,
        carried: Vec::new(),
    };
    vec![
        entry(node, Body::Transfer(leave)),
        entry(to.frame.node, Body::Transfer(arrive)),
    ]
}

#[test]
/// #8937: who a closed container shows a hidden body to follows its links as the log makes and ends them, and the
/// log's reader answers as the tree does at every step. One looks in by its body, a second by its Soul; the first
/// stops; the first looks again, its body leaves for another zone and comes back (#8962), and is removed; the
/// hider steps out and hides again; a third looks in from a carrier that leaves and settles in another zone.
fn the_logs_reader_answers_who_sees_inside_as_the_tree_does_while_the_audience_changes() {
    let mut b = Both::new();
    let zone = b.h.zone;
    let id = |n: u64| Id::new(zone.scope(), 8_937_000 + n).unwrap();
    let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
    let (crate_, hider, first, second) = (id(1), id(2), id(3), id(4));
    let all = [
        crate_,
        hider,
        first,
        second,
        soul(1),
        soul(2),
        soul(3),
        zone,
    ];
    b.apply(vec![changes(
        zone,
        vec![
            make(crate_, BOX, pose(zone, None)),
            make(hider, BODY, pose(zone, None)),
            make(first, BODY, pose(zone, None)),
            make(second, BODY, pose(zone, None)),
            link(id(11), BODY_OF, [hider, soul(1)]),
            link(id(12), BODY_OF, [first, soul(2)]),
            link(id(13), BODY_OF, [second, soul(3)]),
        ],
    )]);
    b.agree(&all, "in the open");
    assert!(!b.inside.shows_to(hider, soul(2)), "nothing is inside");
    b.apply(hand(&b.h, id(20), hider, pose(crate_, Some(2))));
    b.agree(&all, "hidden");
    assert!(b.inside.hides_from(hider, first) && b.inside.hides_from(hider, second));
    b.apply(vec![changes(
        crate_,
        vec![link(id(30), "souls:opener", [crate_, first])],
    )]);
    b.agree(&all, "the first looks in");
    assert!(b.inside.shows_to(hider, soul(2)) && !b.inside.shows_to(hider, soul(3)));
    b.apply(vec![changes(
        crate_,
        vec![link(id(31), "souls:opener", [crate_, soul(3)])],
    )]);
    b.agree(&all, "the second looks in");
    assert!(b.inside.shows_to(hider, soul(2)) && b.inside.shows_to(hider, soul(3)));
    b.apply(vec![changes(crate_, vec![Change::Unlink { link: id(30) }])]);
    b.agree(&all, "the first stops");
    assert!(!b.inside.shows_to(hider, soul(2)) && b.inside.shows_to(hider, soul(3)));
    // A link of another type at the container shows nobody anything.
    b.apply(vec![changes(
        crate_,
        vec![link(id(32), OWNS, [crate_, first])],
    )]);
    b.agree(&all, "the first owns it");
    assert!(!b.inside.shows_to(hider, soul(2)));
    // The first looks again, and its body is removed: its link went with it.
    b.apply(vec![changes(
        crate_,
        vec![link(id(33), "souls:opener", [crate_, first])],
    )]);
    b.agree(&all, "the first looks again");
    assert!(b.inside.shows_to(hider, soul(2)));
    // #8962: the first's body leaves for another zone and is in flight, not yet arrived: the tree holds it as no
    // node, and its link to its Soul went with it, so its Soul sees in no more. The arrive is refused and the body
    // comes back: its Soul sees in again.
    let away = |n: u64| Id::new(Scope([0x62; 16]), n).unwrap();
    let leave = TransferRec::Leave {
        transfer: id(23),
        node: first,
        lineage: b.h.lineage,
        zone: away(1),
        pose: pose(away(2), None),
    };
    b.apply(vec![entry(first, Body::Transfer(leave))]);
    b.agree(&all, "the first is in flight");
    assert!(!b.inside.shows_to(hider, soul(2)), "in flight: nobody's");
    let back = TransferRec::Return {
        transfer: id(23),
        reason: Name::new("souls:arrive-refused").unwrap(),
    };
    b.apply(vec![entry(zone, Body::Transfer(back))]);
    b.agree(&all, "the first is back");
    assert!(b.inside.shows_to(hider, soul(2)));
    b.apply(vec![changes(first, vec![Change::Remove { node: first }])]);
    b.agree(&all, "the first is gone");
    assert!(!b.inside.shows_to(hider, soul(2)) && !b.inside.links_at.contains_key(&first));
    // Out and in again: in the open nobody is asked, and the second still looks in after.
    b.apply(hand(&b.h, id(21), hider, pose(zone, None)));
    b.agree(&all, "stepped out");
    assert!(
        !b.inside.shows_to(hider, soul(3)),
        "in the open, not inside"
    );
    b.apply(hand(&b.h, id(22), hider, pose(crate_, Some(2))));
    b.apply(vec![changes(crate_, vec![Change::Unlink { link: id(31) }])]);
    b.agree(&all, "hidden again, shut");
    assert!(!b.inside.shows_to(hider, soul(3)));
    // #8962: a body under one in flight is in flight too. A third looks in from where it rests on a carrier, and
    // the carrier leaves for another zone with it: its Soul sees in no more. The carrier settles there.
    let (carrier, third) = (id(5), id(6));
    let more = [carrier, third, soul(4)];
    let all: Vec<Id> = all.into_iter().chain(more).collect();
    b.apply(vec![
        changes(
            zone,
            vec![
                make(carrier, BODY, pose(zone, None)),
                make(third, BODY, pose(carrier, Some(1))),
                link(id(14), BODY_OF, [third, soul(4)]),
            ],
        ),
        changes(crate_, vec![link(id(34), "souls:opener", [crate_, third])]),
    ]);
    b.agree(&all, "the third looks in from a carrier");
    assert!(b.inside.shows_to(hider, soul(4)));
    let leave = TransferRec::Leave {
        transfer: id(24),
        node: carrier,
        lineage: b.h.lineage,
        zone: away(1),
        pose: pose(away(2), None),
    };
    b.apply(vec![entry(carrier, Body::Transfer(leave))]);
    b.agree(&all, "the carrier is in flight");
    assert!(!b.inside.shows_to(hider, soul(4)), "under one in flight");
    let settle = TransferRec::Settle { transfer: id(24) };
    b.apply(vec![entry(zone, Body::Transfer(settle))]);
    // The tree keeps the crate's own link to the settled third's id, which is no Soul and no node here; the log's
    // reader lets it go with the third. Every Soul and every node still here is answered alike.
    let here: Vec<Id> = all
        .into_iter()
        .filter(|n| ![carrier, third].contains(n))
        .collect();
    b.agree(&here, "the carrier settled elsewhere");
    assert!(!b.inside.shows_to(hider, soul(4)) && !b.inside.links_at.contains_key(&third));
}

#[test]
/// #8937: every closed container above a thing counts. A body in a closed key in a crate is shown only to a Soul
/// both show their contents to; the log's reader answers as the tree does.
fn the_logs_reader_asks_every_closed_container_above() {
    let mut b = Both::new();
    let zone = b.h.zone;
    let id = |n: u64| Id::new(zone.scope(), 8_937_100 + n).unwrap();
    let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
    let (crate_, key, hider, looker) = (id(1), id(2), id(3), id(4));
    let all = [crate_, key, hider, looker, soul(1), soul(2), zone];
    b.apply(vec![changes(
        zone,
        vec![
            make(crate_, BOX, pose(zone, None)),
            make(key, THING, pose(crate_, Some(1))),
            make(hider, BODY, pose(key, Some(1))),
            make(looker, BODY, pose(zone, None)),
            link(id(11), BODY_OF, [hider, soul(1)]),
            link(id(12), BODY_OF, [looker, soul(2)]),
            link(id(30), "souls:opener", [crate_, looker]),
        ],
    )]);
    b.agree(&all, "the outer shows");
    assert!(b.inside.shows_to(key, soul(2)), "the key itself is shown");
    assert!(
        !b.inside.shows_to(hider, soul(2)),
        "what the key holds is not"
    );
    b.apply(vec![changes(key, vec![link(id(31), OWNS, [key, looker])])]);
    b.agree(&all, "both show");
    assert!(b.inside.shows_to(hider, soul(2)));
    b.apply(vec![changes(crate_, vec![Change::Unlink { link: id(30) }])]);
    b.agree(&all, "the inner alone shows");
    assert!(!b.inside.shows_to(hider, soul(2)));
}

#[test]
/// #3915: what a Soul may see is one question with one answer, over every pair of a thing and a Soul, whatever a tick
/// writes: asked of the tree with that tick's entries it is what it is of the tree they leave. It is what the
/// closed containers above, the audience of each node above and the Soul's own body say; and what a Soul may see the
/// sync copy does not withhold from it.
fn what_a_soul_may_see_is_one_answer_before_and_after_the_ticks_entries_land() {
    let mut b = Both::new();
    let zone = b.h.zone;
    let id = |n: u64| Id::new(zone.scope(), 3_915_000 + n).unwrap();
    let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
    let kind = |plain: &str| {
        let mut kinds = b.h.kinds.iter().map(Name::as_str);
        let full = kinds.find(|k| k.split('@').next() == Some(plain));
        full.expect("a kind of the fixture").to_owned()
    };
    let plain_kind = kind("souls:sofa");
    let (crate_, key, thing, inner, group) = (id(1), id(2), id(3), id(4), id(5));
    let (one, two, three, nobody) = (id(11), id(12), id(13), id(14));
    let (ones, twos_body, groups, held) = (id(21), id(22), id(23), id(24));
    let (later, in_later) = (id(31), id(32));
    let things = [
        crate_, key, thing, inner, group, one, two, three, nobody, ones, twos_body, groups, held,
        later, in_later,
    ];
    let souls = [soul(1), soul(2), soul(3), nobody];
    // What is shown to one audience is written by an entry of that audience.
    let shown_to = |node: Id, of: Id| {
        let mut c = make(node, &plain_kind, pose(zone, None));
        if let Change::Create { audience, .. } = &mut c {
            *audience = Audience::Of(of);
        }
        let mut e = changes(zone, vec![c]);
        e.envelope.audience = Audience::Of(of);
        e
    };
    let at = |node: Id, c: Change| vec![changes(node, vec![c])];
    let opener = |n: u64, ends: [Id; 2]| link(id(n), "souls:opener", ends);
    let everything = changes(
        zone,
        vec![
            make(crate_, BOX, pose(zone, None)),
            make(key, THING, pose(zone, None)),
            make(thing, &plain_kind, pose(zone, None)),
            make(inner, &plain_kind, pose(crate_, Some(1))),
            make(group, &plain_kind, pose(zone, None)),
            make(one, BODY, pose(zone, None)),
            make(two, BODY, pose(zone, None)),
            make(three, BODY, pose(zone, None)),
            make(nobody, BODY, pose(zone, None)),
            make(held, &plain_kind, pose(two, Some(1))),
            link(id(41), BODY_OF, [one, soul(1)]),
            link(id(42), BODY_OF, [two, soul(2)]),
            link(id(43), BODY_OF, [three, soul(3)]),
        ],
    );
    let private = vec![
        shown_to(ones, soul(1)),
        shown_to(twos_body, two),
        shown_to(groups, group),
    ];
    let made_and_filled = vec![changes(
        zone,
        vec![
            make(later, BOX, pose(zone, None)),
            make(in_later, &plain_kind, pose(later, Some(1))),
            opener(52, [later, two]),
        ],
    )];
    let h = &b.h.clone();
    let ticks = [
        ("all made", vec![everything]),
        ("things shown to one audience alone", private),
        (
            "a thing put in",
            hand(h, id(60), thing, pose(crate_, Some(2))),
        ),
        ("the first looks in", at(crate_, opener(51, [crate_, one]))),
        (
            "a closed one put in",
            hand(h, id(61), key, pose(crate_, Some(3))),
        ),
        (
            "the thing put in that",
            hand(h, id(62), thing, pose(key, Some(1))),
        ),
        (
            "the first owns that",
            at(key, link(id(53), OWNS, [key, soul(1)])),
        ),
        (
            "the second hides in it",
            hand(h, id(63), two, pose(key, Some(2))),
        ),
        (
            "and takes the thing",
            hand(h, id(64), thing, pose(two, Some(2))),
        ),
        ("one made, filled and looked into", made_and_filled),
        (
            "the third joins the group",
            at(group, link(id(54), MEMBER, [group, soul(3)])),
        ),
        (
            "the first looks in no more",
            at(crate_, Change::Unlink { link: id(51) }),
        ),
        (
            "the second steps out",
            hand(h, id(65), two, pose(zone, None)),
        ),
        ("a thing is gone", at(inner, Change::Remove { node: inner })),
        ("a body is gone", at(two, Change::Remove { node: two })),
        (
            "a container is gone with all in it",
            at(crate_, Change::Remove { node: crate_ }),
        ),
    ];
    let mut said: BTreeMap<InView, usize> = BTreeMap::new();
    let mut changed = 0;
    for (tick, effects) in ticks {
        let look = |b: &Both, out: &[Effect]| -> Vec<InView> {
            let of = |t: Id| souls.map(|s| b.closed.sight((&b.tree, out), t, s));
            things.iter().flat_map(|t| of(*t)).collect()
        };
        let (before, with) = (look(&b, &[]), look(&b, &effects));
        b.apply(effects);
        let after = look(&b, &[]);
        changed += before.iter().zip(&after).filter(|(a, b)| a != b).count();
        let withhold = Withhold::new(b.closed.clone());
        let tree = &b.tree;
        let pairs = things.iter().flat_map(|t| souls.map(|s| (*t, s)));
        for (i, (t, s)) in pairs.enumerate() {
            let pair = format!("{tick}: {} for {}", show(t), show(s));
            assert_eq!(with[i], after[i], "{pair}");
            let node = |n: Id| tree.node(tree.handle(n)?);
            let up = || std::iter::successors(node(t), |n| node(n.parent()?));
            let member = |of: Id| {
                let mut links = tree.links_at(of).iter();
                links.any(|e| tree.ty(e).as_str() == MEMBER && e.other == s)
            };
            let own = up().any(|n| soul_of(tree, n.id()) == s);
            let private = up().any(|n| match n.audience() {
                Audience::Everyone => false,
                Audience::Of(of) => of != s && soul_of(tree, of) != s && !member(of),
            });
            let want = match node(t) {
                None => InView::Gone,
                Some(_) if own => InView::Shown,
                Some(_) if private || b.closed.hides_from(tree, t, s) => InView::Kept,
                Some(_) => InView::Shown,
            };
            assert_eq!(after[i], want, "{pair}");
            if want == InView::Shown {
                assert!(!withhold.withheld(tree, Some(Actor::Soul(s)), t), "{pair}");
            }
            *said.entry(want).or_default() += 1;
        }
        let sees = |t: Id, n: u64| b.closed.sight((tree, &[]), t, soul(n));
        // What goes to everyone names what a Soul nobody has told of anything may see, and no more.
        let containers = Containers::of(&b.closed, tree);
        for t in things.into_iter().filter(|t| tree.handle(*t).is_some()) {
            let named = !b.closed.hidden_from_all(tree, t);
            assert_eq!(named, sees(t, 99) == InView::Shown, "{tick}: {}", show(t));
            let words = format!("{} is near", show(t));
            let kept = |id| b.closed.hidden_from_all(tree, id);
            let said = unsaid(tree, &containers, &words, &[], &kept);
            let unseen = format!("{UNSEEN} is near");
            assert_eq!(said, (!named).then_some(unseen), "{tick}: {words}");
        }
        match tick {
            "things shown to one audience alone" => {
                assert!(b.closed.hidden_from_all(tree, ones));
                assert_eq!(
                    [1, 2, 3].map(|n| sees(ones, n) == InView::Shown),
                    [true, false, false]
                );
                assert_eq!(
                    [1, 2, 3].map(|n| sees(twos_body, n) == InView::Shown),
                    [false, true, false]
                );
                assert_eq!([1, 2, 3].map(|n| sees(groups, n)), [InView::Kept; 3]);
            }
            "the first looks in" => {
                assert_eq!(
                    [1, 2, 3].map(|n| sees(thing, n) == InView::Shown),
                    [true, false, false]
                );
            }
            "the thing put in that" => {
                assert_eq!(sees(thing, 1), InView::Kept, "both are asked")
            }
            "and takes the thing" => {
                assert_eq!(
                    [1, 2, 3].map(|n| sees(thing, n) == InView::Shown),
                    [true, true, false]
                );
            }
            "the third joins the group" => assert_eq!(sees(groups, 3), InView::Shown),
            _ => {}
        }
    }
    println!("#3915: {said:?} pairs, {changed} changed by a tick's entries");
    assert!(said.len() == 3 && changed > 20);
    assert_eq!(
        b.closed.sight((&b.tree, &[]), id(999), soul(1)),
        InView::Gone,
        "one that never was"
    );
}

#[test]
/// #8937: on a doubt, closed. A body two Souls are linked to as theirs is nobody's to the log's reader, so a link
/// to it shows nobody the contents.
fn a_body_of_two_souls_sees_into_nothing() {
    let id = |n| Id::new(Scope([0x89; 16]), n).unwrap();
    let (room, crate_, key, body, one, two) = (id(1), id(2), id(3), id(4), id(5), id(6));
    let rule = r#"{"closed": {"audience": {"rule": "linked", "link": "opener"}, "fields": []}}"#;
    let rule = replica::rules::json::parse(rule).unwrap();
    let mut inside = Inside::new(&Closed::of(&[("souls:crate".to_owned(), rule)]));
    let made = vec![
        make(crate_, BOX, pose(room, None)),
        make(key, THING, pose(crate_, Some(1))),
        make(body, BODY, pose(room, None)),
        link(id(11), BODY_OF, [body, one]),
        link(id(20), "souls:opener", [crate_, body]),
    ];
    inside.apply(&changes(room, made));
    assert!(inside.shows_to(key, one));
    inside.apply(&changes(room, vec![link(id(12), BODY_OF, [body, two])]));
    assert!(!inside.shows_to(key, one) && !inside.shows_to(key, two));
    inside.apply(&changes(room, vec![Change::Unlink { link: id(11) }]));
    assert!(inside.shows_to(key, two) && !inside.shows_to(key, one));
}

#[test]
/// #9226: an activity in the open with a member that hides in a crate the looker does not see into, and one it
/// does. Its fields name the member still; what everyone is told of an entry that writes them does not, and the
/// hider is told of its own body. The index of what fields name follows the log, and a refusal's words name only
/// what their reader sees.
fn a_member_that_hides_is_named_to_nobody_it_is_hidden_from() {
    let mut b = Both::new();
    let zone = b.h.zone;
    let id = |n: u64| Id::new(zone.scope(), 9_226_000 + n).unwrap();
    let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
    let (crate_, hider, other, looker, ring) = (id(1), id(2), id(3), id(4), id(5));
    let set = |field, to| Change::Set {
        node: ring,
        field,
        to,
        by: None,
    };
    let members = |of: &[(u64, Id)]| {
        let row = |(n, body): &(u64, Id)| {
            Value::Array(vec![Value::Uint(1), body.to_value(), soul(*n).to_value()])
        };
        Value::Array(of.iter().map(row).collect())
    };
    let mut index = named::Named::new(&b.tree);
    let mut containers = Containers::of(&b.closed, &b.tree);
    let first = vec![
        make(crate_, BOX, pose(zone, None)),
        make(hider, BODY, pose(zone, None)),
        make(other, THING, pose(zone, None)),
        make(looker, BODY, pose(zone, None)),
        make(ring, THING, pose(zone, None)),
        link(id(11), BODY_OF, [hider, soul(1)]),
        link(id(12), BODY_OF, [other, soul(2)]),
        link(id(13), BODY_OF, [looker, soul(3)]),
        link(id(14), "souls:opener", [crate_, looker]),
    ];
    let wrote = changes(ring, vec![set(204, members(&[(1, hider), (2, other)]))]);
    let part = b.apply(vec![changes(zone, first), wrote]);
    index.applied(&b.tree, &part);
    containers.applied(&b.closed, &b.tree, &part);
    let hiding = BTreeSet::from([hider]);
    assert_eq!(index.holders(&b.tree, &hiding), BTreeSet::from([ring]));
    assert!(index.as_read(&b.tree));

    let both = changes(ring, vec![set(204, members(&[(1, hider), (2, other)]))]);
    assert!(b.inside.named(&both, &[]).is_empty(), "in the open");
    let part = b.apply(hand(&b.h, id(20), hider, pose(crate_, Some(1))));
    index.applied(&b.tree, &part);
    let named = b.inside.named(&both, &[]);
    assert_eq!(named, hiding);
    assert!(b.inside.named(&both, &[hider]).is_empty(), "it is about it");
    let without = changes(ring, vec![set(204, members(&[(2, other)]))]);
    let told = |soul| b.inside.told(&both, &named, soul);
    assert_eq!(told(None), Some(without.clone()), "everyone");
    assert_eq!(told(Some(soul(2))), Some(without), "the other member");
    assert_eq!(told(Some(soul(1))), Some(both.clone()), "its own Soul");
    assert_eq!(told(Some(soul(3))), Some(both.clone()), "one who sees in");
    let alone = changes(ring, vec![set(205, hider.to_value())]);
    assert_eq!(b.inside.told(&alone, &named, None), None, "nothing is left");

    // The words of a refusal: the hider's id by its scope's first byte, twice, and whole; the other member's.
    let whole = |i: Id| {
        let hex = replica::encode::to_hex(&i.scope().0);
        format!("{hex}:{}", i.counter())
    };
    let said = |a: String, b: String| {
        format!("role:one by {a}; {a}, {b}; {} at 12:30 (x{a})", show(other))
            .replace(&format!("x{a}"), &format!("x{}", show(hider)))
    };
    let words = said(show(hider), whole(hider));
    let read = |s: Id| {
        let hidden = |i: Id| b.closed.hidden_from_soul(&b.tree, i, s);
        unsaid(&b.tree, &containers, &words, &[], &hidden)
    };
    let unseen = said(UNSEEN.to_owned(), UNSEEN.to_owned());
    assert_eq!(read(soul(2)), Some(unseen));
    assert_eq!(read(soul(1)), None, "its own body");
    assert_eq!(read(soul(3)), None, "seen into");
    // Given by the reader itself it is said back, by its short form or whole, and only it; so is one that never was.
    let hidden = |i: Id| b.closed.hidden_from_soul(&b.tree, i, soul(2));
    let to = |words: &str, given: &[Id]| unsaid(&b.tree, &containers, words, given, &hidden);
    assert_eq!(to(&words, &[hider]), None, "its own words");
    let never = id(999);
    assert_eq!(to(&show(never), &[never]), None, "one that never was");
    assert_eq!(
        to(&format!("{} by {}", show(never), show(hider)), &[never]),
        Some(format!("{} by {UNSEEN}", show(never))),
        "the one not given"
    );
    // What is asked of is what is hidden, from the containers followed as from those read whole.
    for kept in [&containers, &Containers::of(&b.closed, &b.tree)] {
        let inside: BTreeSet<Id> = kept.inside(&b.tree).collect();
        assert_eq!(inside, b.closed.hidden(&b.tree));
        assert!(inside.contains(&hider));
    }

    // One shown to a Soul alone, made later, is as unsaid to another, and said to that Soul (#3915).
    let note = id(77);
    let mut own = make(note, THING, pose(zone, None));
    if let Change::Create { audience, .. } = &mut own {
        *audience = Audience::Of(soul(1));
    }
    let mut own = changes(zone, vec![own]);
    own.envelope.audience = Audience::Of(soul(1));
    let part = b.apply(vec![own]);
    containers.applied(&b.closed, &b.tree, &part);
    for kept in [&containers, &Containers::of(&b.closed, &b.tree)] {
        let read = |s: Id| {
            let hidden = |i: Id| b.closed.hidden_from_soul(&b.tree, i, s);
            unsaid(&b.tree, kept, &show(note), &[], &hidden)
        };
        assert_eq!(read(soul(2)), Some(UNSEEN.to_owned()));
        assert_eq!(read(soul(1)), None);
    }

    // The activity's node removed: the index lets go of it.
    let part = b.apply(vec![changes(ring, vec![Change::Remove { node: ring }])]);
    index.applied(&b.tree, &part);
    assert!(index.holders(&b.tree, &hiding).is_empty() && index.as_read(&b.tree));
}

#[test]
/// What an operator of the site may write, by the effects of an undo or a redo and by the operations of an edit: in
/// the open all, a whole container among it, and else nothing. The creator is held to none of it.
fn an_operator_writes_nothing_that_is_not_in_the_open() {
    use replica::edit::claims::F_CLAIMS;
    use replica::edit::{Op, Ref};
    let mut b = Both::new();
    let zone = b.h.zone;
    let id = |n: u64| Id::new(zone.scope(), 9_990_000 + n).unwrap();
    let (crate_, inside, open, tie) = (id(1), id(2), id(3), id(4));
    // (the fixture's world has no groups of its own)
    let group = id(11);
    let groups = format!(
        "{}@1220{}",
        replica::audience::AUDIENCE_KIND,
        "0".repeat(64)
    );
    (b.h.kinds).push(Name::new(&groups).unwrap());
    b.apply(vec![changes(
        zone,
        vec![
            make(crate_, BOX, pose(zone, None)),
            make(inside, THING, pose(crate_, Some(1))),
            make(open, THING, pose(zone, None)),
            make(group, &groups, pose(zone, None)),
            link(tie, "souls:owns", [open, inside]),
        ],
    )]);
    let person = Id::new(Scope([9; 16]), 1).unwrap();
    let creator = Actor::Creator(person);
    let actor = Actor::Creator(replica::operator::of_principal(person).unwrap());
    let set = |node, field| Change::Set {
        node,
        field,
        to: Value::Uint(1),
        by: None,
    };
    let moved = |node, from, to| Change::Reparent {
        node,
        from: Frame {
            node: from,
            slot: None,
        },
        pose: to,
    };
    let mut kept_to_one = make(id(9), THING, pose(zone, None));
    if let Change::Create { audience, .. } = &mut kept_to_one {
        *audience = Audience::Of(person);
    }
    let not_open = Err("operator.not-in-the-open");
    let brought = vec![
        make(id(7), BOX, pose(zone, None)),
        make(id(8), THING, pose(id(7), Some(1))),
        link(id(10), "souls:owns", [open, id(8)]),
    ];
    for (what, wrote, says) in [
        (
            "into it",
            vec![make(id(9), THING, pose(crate_, Some(2)))],
            not_open,
        ),
        (
            "under it",
            vec![make(id(9), THING, pose(inside, Some(1)))],
            not_open,
        ),
        ("kept to one", vec![kept_to_one], not_open),
        (
            "beside it",
            vec![make(id(9), THING, pose(zone, None))],
            Ok(()),
        ),
        ("a container with what it holds", brought, Ok(())),
        ("a thing in it", vec![set(inside, 30)], not_open),
        ("a thing in the open", vec![set(open, 30)], Ok(())),
        (
            "the claims",
            vec![set(zone, F_CLAIMS)],
            Err("operator.claims"),
        ),
        (
            "put in",
            vec![moved(open, zone, pose(crate_, Some(2)))],
            not_open,
        ),
        (
            "moved in it",
            vec![moved(inside, crate_, pose(crate_, Some(2)))],
            not_open,
        ),
        ("moved", vec![moved(open, zone, pose(zone, None))], Ok(())),
        ("out of it", vec![Change::Remove { node: inside }], not_open),
        (
            "a group elsewhere",
            vec![moved(group, zone, pose(zone, None))],
            not_open,
        ),
        (
            "a group away",
            vec![Change::Remove { node: group }],
            not_open,
        ),
        (
            "the container",
            vec![Change::Remove { node: crate_ }],
            Ok(()),
        ),
        (
            "tied to it",
            vec![link(id(9), "souls:owns", [open, inside])],
            not_open,
        ),
        ("let go of it", vec![Change::Unlink { link: tie }], not_open),
    ] {
        let effects = [changes(zone, wrote)];
        for turned in [true, false] {
            // Only what an undo or a redo brings back whole comes with what it held.
            let says = match what {
                "a container with what it holds" if !turned => not_open,
                _ => says,
            };
            let asked = |a| b.closed.open_to_operator(a, &b.tree, &effects, turned);
            assert_eq!(asked(actor).map_err(|r| r.name), says, "{what}, {turned}");
            assert_eq!(asked(creator), Ok(()), "{what}, by the creator");
        }
    }
    // What no edit writes is no operator's, whatever it is.
    let mut other = changes(zone, Vec::new());
    other.body = Body::Time(Vec::new());
    let asked = |a| (b.closed).open_to_operator(a, &b.tree, std::slice::from_ref(&other), false);
    assert_eq!(asked(actor).map_err(|r| r.name), not_open);
    assert_eq!(asked(creator), Ok(()));

    // An edit checked while its thing stood in the open, the thing put away before the tick that writes it.
    let away = [Op::Remove {
        node: Ref::Node(open),
    }];
    let still = |b: &Both, a| b.closed.still_open(a, &b.tree, &away).map_err(|r| r.name);
    assert_eq!(still(&b, actor), Ok(()));
    b.apply(hand(&b.h, id(20), open, pose(crate_, Some(2))));
    assert_eq!(still(&b, actor), not_open);
    assert_eq!(still(&b, creator), Ok(()));
}

#[test]
/// The ways round what an operator may not write, each by the operation asked for and by the effects about to be
/// written: a link's row, a link that ties somebody to a thing, a lock, a mark, a borrowed entry, a kind that a creator
/// defined, a new revision of one, a thing placed with it, a Soul's body and its hands. The creator is held to none
/// of it.
fn an_operator_changes_who_may_by_no_side_way() {
    use replica::edit::claims::F_CLAIMS;
    use replica::edit::{Op, Ref, Spot};
    use replica::kinds::defined;
    use replica::tree::F_BORROWS;
    use replica::who_may::{F_ACCESS, F_OWNER};
    const LOCKED: u64 = 40;
    const NOTES: u64 = 41;
    const COINS: u64 = 28;
    const OPEN: u64 = 60;
    let mut b = Both::new();
    let shut = r#"{"closed": {"audience": {"rule": "linked", "link": "opener"}, "fields": []},
            "state": {"locked": {"n": 40, "type": "bool", "audience": {"rule": "everyone"}},
                "notes": {"n": 41, "type": "list", "audience": {"rule": "linked", "link": "organizer"}}}}"#;
    let entry = replica::rules::json::parse(shut).unwrap();
    b.closed = Closed::of(&[("souls:crate".to_owned(), entry)]);
    let zone = b.h.zone;
    let id = |n: u64| Id::new(zone.scope(), 9_980_000 + n).unwrap();
    let (chest, post, other, purse) = (id(1), id(2), id(3), id(4));
    let (looks, keeps, plain_tie, body) = (id(5), id(6), id(7), id(8));
    let (held, by_body) = (id(10), id(11));
    // A creator's kind: its coins are its treasurer's to see, and it has a lock and a keeper.
    let record = |coins: &str, more: &str| {
        format!(
            r#"{{"format":"souls-entry/1","kind":"garden:purse","owner":"thing","state":{{
                    "coins":{{"n":28,"type":"int","unit":"count","default":0,"min":0,"max":99,"audience":{coins}}},
                    "locked":{{"n":29,"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}{more}}},
                    "links":{{"treasurer":{{"n":1,"from":"soul","most":1,"audience":{{"rule":"everyone"}}}},
                        "keeper":{{"n":2,"from":"body","most":1,"audience":{{"rule":"everyone"}}}}}},
                    "geometry":{{"bounds_mm":[200,200,200]}},"text":{{"name":"purse"}}}}"#
        )
    };
    let define = |node: Id, record: &str| {
        let d = defined::read(record.as_bytes(), &|_| false).expect("a record");
        let fields = [
            (defined::NAME, Value::Text(Name::new(&d.full).unwrap())),
            (defined::ENTRY, Value::Bytes(d.bytes.clone())),
        ];
        let made = Change::Create {
            node,
            kind: Name::new(&defined::kind().0).unwrap(),
            pose: pose(zone, None),
            audience: Audience::Everyone,
            fields: fields.into(),
        };
        (made, d.full)
    };
    let (first, full) = define(
        id(20),
        &record(r#"{"rule":"linked","link":"treasurer"}"#, ""),
    );
    b.apply(vec![changes(zone, vec![first])]);
    b.apply(vec![changes(
        zone,
        vec![
            make(chest, BOX, pose(zone, None)),
            make(post, THING, pose(zone, None)),
            make(other, THING, pose(zone, None)),
            make(purse, &full, pose(zone, None)),
            link(looks, "souls:opener", [chest, post]),
            link(keeps, "garden:keeper", [purse, post]),
            link(plain_tie, "garden:beside", [post, other]),
            make(body, BODY, pose(zone, None)),
            link(id(9), BODY_OF, [body, Id::new(Scope([9; 16]), 2).unwrap()]),
            make(held, THING, pose(body, Some(1))),
            link(by_body, "garden:beside", [other, body]),
        ],
    )]);
    let person = Id::new(Scope([9; 16]), 1).unwrap();
    let actor = Actor::Creator(replica::operator::of_principal(person).unwrap());
    let (closed, claims, rights) = (
        Err("operator.not-in-the-open"),
        Err("operator.claims"),
        Err("operator.rights"),
    );

    let node = Ref::Node;
    let set = |id: Id, field: u64, to: Value| Op::Set {
        node: node(id),
        field,
        to,
    };
    let tie = |ty: &str, ends: [Ref; 2], field: Option<u64>| Op::Link {
        name: 9,
        ty: Name::new(ty).unwrap(),
        ends,
        owner: End::First,
        field: field.unwrap_or(0),
        row: field.map(|_| Value::Uint(1)).into_iter().collect(),
        door: None,
        bare: field.is_none(),
    };
    let here = Spot {
        slot: None,
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::None,
    };
    let place = |kind: &str, fields: &[(u64, Value)]| Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: node(zone),
        at: here,
        audience: Audience::Everyone,
        fields: fields.iter().cloned().collect(),
    };
    let (no, one) = (Value::Uint(0), Value::Uint(1));
    let entry = |k: &str| Value::Text(Name::new(k).unwrap());
    let (mug, crate_) = (entry("eden:coffee_mug"), entry("souls:crate"));
    let row = || vec![Value::Array(vec![one.clone(), one.clone()])];
    let new = Ref::New(1);
    for (what, asked, says) in [
        (
            "the claims, by a link's row",
            vec![tie(
                "garden:beside",
                [node(zone), node(post)],
                Some(F_CLAIMS),
            )],
            claims,
        ),
        (
            "a kept field, by a link's row",
            vec![tie("garden:beside", [node(chest), node(post)], Some(NOTES))],
            closed,
        ),
        (
            "a kept field of its own, by a link's row",
            vec![
                place(BOX, &[]),
                tie("garden:beside", [new, node(post)], Some(NOTES)),
            ],
            closed,
        ),
        (
            "an open field, by a link's row",
            vec![tie("garden:beside", [node(post), node(chest)], Some(OPEN))],
            Ok(()),
        ),
        (
            "one who sees in",
            vec![tie("souls:opener", [node(chest), node(post)], None)],
            closed,
        ),
        (
            "one who will see into its own",
            vec![
                place(BOX, &[]),
                tie("souls:opener", [new, node(post)], None),
            ],
            closed,
        ),
        (
            "one who reads a kept field",
            vec![tie("garden:treasurer", [node(purse), node(post)], None)],
            closed,
        ),
        (
            "one who may unlock",
            vec![tie("garden:keeper", [node(purse), node(post)], None)],
            rights,
        ),
        (
            "a thing to a thing",
            vec![tie("garden:beside", [node(post), node(chest)], None)],
            Ok(()),
        ),
        ("unlocked", vec![set(chest, LOCKED, no.clone())], rights),
        (
            "unlocked, a creator's kind",
            vec![set(purse, 29, no.clone())],
            rights,
        ),
        ("given away", vec![set(post, F_OWNER, one.clone())], rights),
        (
            "made public",
            vec![set(post, F_ACCESS, one.clone())],
            rights,
        ),
        (
            "another entry on a chest",
            vec![set(chest, F_BORROWS, mug.clone())],
            rights,
        ),
        (
            "another entry on a post",
            vec![set(post, F_BORROWS, mug.clone())],
            Ok(()),
        ),
        (
            "a chest's entry on a post",
            vec![set(post, F_BORROWS, crate_.clone())],
            rights,
        ),
        (
            "what a creator's kind keeps",
            vec![set(purse, COINS, one.clone())],
            closed,
        ),
        (
            "a kept field, by rows",
            vec![Op::Rows {
                node: node(chest),
                field: NOTES,
                rows: row(),
            }],
            closed,
        ),
        (
            "a kept field, by rows out",
            vec![Op::RowsOut {
                node: node(chest),
                field: NOTES,
                rows: row(),
            }],
            closed,
        ),
        (
            "a new thing with a kept field",
            vec![place(BOX, &[(NOTES, one.clone())])],
            closed,
        ),
        (
            "a new thing, then its kept field",
            vec![
                place(BOX, &[]),
                Op::Set {
                    node: new,
                    field: NOTES,
                    to: one.clone(),
                },
            ],
            closed,
        ),
        (
            "a new thing, locked and marked",
            vec![place(
                BOX,
                &[(LOCKED, one.clone()), (F_ACCESS, one.clone())],
            )],
            Ok(()),
        ),
        (
            "a Soul's body away",
            vec![Op::Remove { node: node(body) }],
            rights,
        ),
        (
            "a Soul's body elsewhere",
            vec![Op::Move {
                node: node(body),
                at: here,
            }],
            rights,
        ),
        (
            "a field of a Soul's body",
            vec![set(body, OPEN, one.clone())],
            rights,
        ),
        (
            "a field of what a Soul holds",
            vec![set(held, OPEN, one.clone())],
            rights,
        ),
        (
            "a thing to a Soul's body",
            vec![tie("garden:beside", [node(post), node(body)], None)],
            rights,
        ),
        (
            "a thing to what a Soul holds",
            vec![tie("garden:beside", [node(post), node(held)], None)],
            rights,
        ),
        (
            "into a Soul's hand",
            vec![Op::Place {
                name: 1,
                kind: Name::new(THING).unwrap(),
                parent: node(body),
                at: here,
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }],
            rights,
        ),
        (
            "out of a Soul's hand",
            vec![Op::Remove { node: node(held) }],
            rights,
        ),
        (
            "a list of who is told",
            vec![place(replica::audience::AUDIENCE_KIND, &[])],
            closed,
        ),
    ] {
        let sent = b.closed.unseen_to_operator(&b.tree, &mut asked.clone());
        assert_eq!(sent.map(|_| ()).map_err(|r| r.name), says, "{what}");
    }

    // The same by what is about to be written, whichever operation or turn it comes from.
    let wrote = |node: Id, field: u64, to: &Value| Change::Set {
        node,
        field,
        to: to.clone(),
        by: None,
    };
    let (made, ends) = (id(30), Change::Remove { node: chest });
    let soul = Id::new(Scope([9; 16]), 3).unwrap();
    for (what, effects, says) in [
        ("the claims", vec![wrote(zone, F_CLAIMS, &one)], claims),
        ("a kept field", vec![wrote(chest, NOTES, &one)], closed),
        (
            "what a creator's kind keeps",
            vec![wrote(purse, COINS, &one)],
            closed,
        ),
        ("a lock", vec![wrote(chest, LOCKED, &no)], rights),
        ("a mark", vec![wrote(post, F_ACCESS, &one)], rights),
        ("another entry", vec![wrote(chest, F_BORROWS, &mug)], rights),
        (
            "a chest's entry",
            vec![wrote(post, F_BORROWS, &crate_)],
            rights,
        ),
        (
            "a Soul's body away",
            vec![
                Change::Unlink { link: id(9) },
                Change::Remove { node: body },
            ],
            rights,
        ),
        (
            "a Soul's body elsewhere",
            vec![Change::Reparent {
                node: body,
                from: pose(zone, None).frame,
                pose: pose(zone, None),
            }],
            rights,
        ),
        (
            "a Soul's body back",
            vec![make(made, BODY, pose(zone, None))],
            rights,
        ),
        (
            "a Soul's body back, in what it was in",
            vec![
                make(made, THING, pose(zone, None)),
                make(id(32), BODY, pose(made, None)),
            ],
            rights,
        ),
        (
            "a thing back as a Soul's",
            vec![
                make(made, THING, pose(zone, None)),
                link(id(31), BODY_OF, [made, soul]),
            ],
            rights,
        ),
        (
            "into a Soul's hand",
            vec![make(made, THING, pose(body, Some(2)))],
            rights,
        ),
        (
            "a field of what a Soul holds",
            vec![wrote(held, OPEN, &one)],
            rights,
        ),
        (
            "out of a Soul's hand",
            vec![Change::Remove { node: held }],
            rights,
        ),
        (
            "a thing to a Soul's body",
            vec![link(id(31), "garden:beside", [post, body])],
            rights,
        ),
        (
            "a thing from a Soul's body",
            vec![Change::Unlink { link: by_body }],
            rights,
        ),
        (
            "one who sees in",
            vec![link(id(31), "souls:opener", [chest, other])],
            closed,
        ),
        (
            "one who sees in no more",
            vec![Change::Unlink { link: looks }],
            closed,
        ),
        (
            "one who may unlock",
            vec![link(id(31), "garden:keeper", [purse, other])],
            rights,
        ),
        (
            "one who may unlock no more",
            vec![Change::Unlink { link: keeps }],
            rights,
        ),
        (
            "a thing from a thing",
            vec![Change::Unlink { link: plain_tie }],
            Ok(()),
        ),
        (
            "a chest brought back, with who saw in",
            vec![
                make(made, BOX, pose(zone, None)),
                link(id(31), "souls:opener", [made, post]),
            ],
            Ok(()),
        ),
        (
            "a chest taken away, with who saw in",
            vec![Change::Unlink { link: looks }, ends],
            Ok(()),
        ),
    ] {
        let effects = [changes(zone, effects)];
        for turned in [true, false] {
            // Only what an undo or a redo brings back whole comes with its ties.
            let says = match what {
                "a chest brought back, with who saw in" if !turned => closed,
                _ => says,
            };
            let asked = |a| b.closed.open_to_operator(a, &b.tree, &effects, turned);
            assert_eq!(asked(actor).map_err(|r| r.name), says, "{what}, {turned}");
            let creator = Actor::Creator(person);
            assert_eq!(asked(creator), Ok(()), "{what}, by the creator");
        }
    }

    // Another revision of the creator's kind, which would show the coins to all, opens nothing.
    let (second, _) = define(
        id(21),
        &record(
            r#"{"rule":"everyone"}"#,
            r#","shown":{"n":30,"type":"bool","default":true,"audience":{"rule":"everyone"}}"#,
        ),
    );
    b.apply(vec![changes(zone, vec![second])]);
    let mut stranger = Withhold::new(b.closed.clone());
    stranger.seed(&b.tree);
    let told = stranger.closed.kept_from(&b.tree, None, purse);
    assert_eq!(told, [COINS], "the coins stay the treasurer's");
    let sent = |b: &Both, field: u64| {
        let mut ops = [set(purse, field, one.clone())];
        let sent = b.closed.unseen_to_operator(&b.tree, &mut ops);
        sent.map(|_| ()).map_err(|r| r.name)
    };
    assert_eq!(sent(&b, COINS), closed);

    // One with its lock in another field leaves the lock of what stands where it is.
    let elsewhere = record(r#"{"rule":"linked","link":"treasurer"}"#, "")
        .replace(r#""locked":{"n":29"#, r#""locked":{"n":35"#);
    let (third, _) = define(id(22), &elsewhere);
    b.apply(vec![changes(zone, vec![third])]);
    for field in [29, 35] {
        assert_eq!(sent(&b, field), rights, "{field}");
        let wrote = [changes(zone, vec![wrote(purse, field, &no)])];
        let judged = b.closed.open_to_operator(actor, &b.tree, &wrote, true);
        assert_eq!(judged.map_err(|r| r.name), rights, "{field}");
    }
}

#[test]
/// A field its kind keeps to some is told to them alone, on each way out: the sync copy's records, an entry sent
/// live, and what nobody (the public) is told. The creator is told all; a rule this build does not know keeps the
/// field to the creator; the link as it is now decides, so one who lets go is told no more and one who takes hold
/// is. A world with no such field has nothing left out, and no closed kind is needed for any of it.
fn a_field_kept_to_some_is_told_to_them_alone() {
    let h = header();
    let root = h
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap()
        .clone();
    let mut tree = Tree::start(h.zone, root);
    let base = Part::read(
        &fixture_bytes(FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1).unwrap(),
    )
    .unwrap();
    tree.apply(&h, &base).unwrap();
    let id = |n: u64| Id::new(h.zone.scope(), 9_500_000 + n).unwrap();
    let (thing, body, of, owns, owns_next) = (id(1), id(2), id(3), id(4), id(5));
    let (player, other) = (
        Id::new(Scope([9; 16]), 1).unwrap(),
        Id::new(Scope([9; 16]), 2).unwrap(),
    );
    let entry_json = replica::rules::json::parse(
        r#"{"state": {
                "kept": {"n": 30, "audience": {"rule": "owner"}},
                "open": {"n": 31, "audience": {"rule": "everyone"}},
                "odd": {"n": 32, "audience": {"rule": "friends"}},
                "inside": {"n": 33, "audience": {"rule": "everyone"}},
                "named": {"n": 34, "audience": "everyone"},
                "unwritten": {"n": 35}},
              "closed": {"audience": {"rule": "everyone"}, "fields": ["inside"]}}"#,
    )
    .unwrap();
    let closed = Closed::of(&[("souls:key".to_owned(), entry_json)]);
    assert!(closed.is_empty(), "no closed container in this world");
    assert!(!closed.keeps_none());
    // Only a written rule keeps, and `everyone` by its name alone is everyone's.
    let table = closed.kept_of("souls:key").unwrap();
    assert_eq!(table.keys().copied().collect::<Vec<_>>(), vec![30, 32]);
    let zone = h.zone;
    let create = |node, kind: &str, fields: &[(u64, u64)]| Change::Create {
        node,
        kind: Name::new(kind).unwrap(),
        pose: pose(zone, None),
        audience: Audience::Everyone,
        fields: fields.iter().map(|(n, v)| (*n, Value::Uint(*v))).collect(),
    };
    let link = |link, ty: &str, ends| Change::Link {
        link,
        ty: Name::new(ty).unwrap(),
        ends,
        owner: End::First,
        audience: Audience::Everyone,
    };
    let made = |fields: &[(u64, u64)]| {
        changes(
            zone,
            vec![
                create(thing, THING, fields),
                create(body, BODY, &[]),
                link(of, "souls:body-of", [body, player]),
                link(owns, "souls:owns", [thing, body]),
            ],
        )
    };
    let mut inside = Inside::new(&closed);
    inside.seed(&tree);
    let written = made(&[(30, 5), (31, 1), (32, 2), (33, 3)]);
    assert_eq!(inside.apply_about(&written), None, "nothing is closed");
    tree.apply(&h, &part(&h, tree.next(), vec![made(&[])]))
        .unwrap();
    let soul = |s| Some(Actor::Soul(s));
    let god = Some(Actor::Creator(other));
    // One field asked by its name, as a refusal's words are decided: kept from all but the owner's Soul; a rule
    // not known, from every Soul; an open one, one with no rule written, and a name that is no field, from none.
    let entry_again = replica::rules::json::parse(
        r#"{"state": {"kept": {"n": 30, "audience": {"rule": "owner"}},
                "open": {"n": 31, "audience": {"rule": "everyone"}},
                "odd": {"n": 32, "audience": {"rule": "friends"}},
                "unwritten": {"n": 35}}}"#,
    )
    .unwrap();
    let asked = |field, soul| field_kept(&tree, ("souls:key", &entry_again), field, thing, soul);
    assert!(!asked("kept", Some(player)));
    assert!(asked("kept", Some(other)) && asked("kept", None));
    assert!(asked("odd", Some(player)) && asked("odd", Some(other)));
    for open in ["open", "unwritten", "no_field"] {
        assert!(!asked(open, Some(other)) && !asked(open, None), "{open}");
    }
    assert_eq!(closed.kept_from(&tree, soul(player), thing), vec![32]);
    assert_eq!(closed.kept_from(&tree, soul(other), thing), vec![30, 32]);
    assert_eq!(closed.kept_from(&tree, None, thing), vec![30, 32]);
    assert!(closed.kept_from(&tree, god, thing).is_empty());
    assert!(closed.kept_from(&tree, None, body).is_empty());
    // A record of the thing that holds the field, asked for by its hash.
    let w = Withhold::new(closed.clone());
    let record = |fields: &[u64]| {
        let fields = fields.iter().map(|n| (*n, Value::Uint(1))).collect();
        let m = [(1, thing.to_value()), (6, Value::Map(fields))];
        encode(&Value::Map(m.into())).unwrap()
    };
    assert!(w.withholds_record(&tree, soul(other), &record(&[30, 31])));
    assert!(w.withholds_record(&tree, None, &record(&[30, 31])));
    // And a block of the field, or an index over its blocks (`replica::tree`), which name it in key 12.
    for keys in [[14, 15], [10, 11]] {
        let part = |field: u64| {
            let mut m = BTreeMap::from([(1, thing.to_value()), (12, Value::Uint(field))]);
            m.extend(keys.map(|k| (k, Value::Array(Vec::new()))));
            encode(&Value::Map(m)).unwrap()
        };
        assert!(w.withholds_record(&tree, soul(other), &part(30)));
        assert!(w.withholds_record(&tree, None, &part(30)));
        assert!(!w.withholds_record(&tree, soul(player), &part(30)));
        assert!(!w.withholds_record(&tree, soul(other), &part(31)));
    }
    assert!(!w.withholds_record(&tree, soul(player), &record(&[30, 31])));
    assert!(!w.withholds_record(&tree, god, &record(&[30, 31, 32])));
    assert!(!w.withholds_record(&tree, soul(other), &record(&[31, 33])));
    // An entry sent live, and the public's.
    let set = |field, to| Change::Set {
        node: thing,
        field,
        to: Value::Uint(to),
        by: Some(1),
    };
    let fields_of = |e: &Effect| {
        let mut out = Vec::new();
        replica::unnamed::entry_writes(e, &mut |n, f| out.push((n, f)));
        out
    };
    let both = changes(thing, vec![set(30, 6), set(31, 2)]);
    let only = changes(thing, vec![set(30, 7)]);
    assert_eq!(inside.apply_about(&both), None);
    assert!(inside.writes_kept(&both));
    assert_eq!(inside.kept_told(&both), BTreeSet::from([player]));
    assert_eq!(inside.told_kept(&both, Some(player)), Some(both.clone()));
    let cut = inside
        .told_kept(&both, Some(other))
        .expect("the open field");
    assert_eq!(fields_of(&cut), vec![(thing, 31)]);
    assert_eq!(inside.told_kept(&both, None), Some(cut));
    assert_eq!(inside.told_kept(&only, Some(other)), None);
    assert_eq!(inside.told_kept(&only, None), None);
    assert_eq!(inside.told_kept(&only, Some(player)), Some(only.clone()));
    let public = inside.told_kept(&written, None).expect("the things");
    assert_eq!(fields_of(&public), vec![(thing, 31), (thing, 33)]);
    let mut seen = BTreeMap::from([(30, Value::Uint(5)), (31, Value::Uint(1))]);
    inside.unkept(THING, &mut seen);
    assert_eq!(seen.keys().copied().collect::<Vec<_>>(), vec![31]);
    // The link ends: its Soul is told no more. Another takes hold: that one is.
    let ended = changes(thing, vec![Change::Unlink { link: owns }]);
    assert_eq!(inside.apply_about(&ended), None);
    tree.apply(&h, &part(&h, tree.next(), vec![ended])).unwrap();
    assert_eq!(closed.kept_from(&tree, soul(player), thing), vec![30, 32]);
    assert_eq!(inside.told_kept(&only, Some(player)), None);
    assert!(inside.kept_told(&only).is_empty());
    assert!(w.withholds_record(&tree, soul(player), &record(&[30])));
    let taken = changes(thing, vec![link(owns_next, "souls:owns", [thing, other])]);
    assert_eq!(inside.apply_about(&taken), None);
    tree.apply(&h, &part(&h, tree.next(), vec![taken])).unwrap();
    assert_eq!(closed.kept_from(&tree, soul(other), thing), vec![32]);
    assert_eq!(inside.told_kept(&only, Some(other)), Some(only.clone()));
    assert_eq!(inside.kept_told(&only), BTreeSet::from([other]));
    assert!(!w.withholds_record(&tree, soul(other), &record(&[30])));
    // A world whose kinds keep no field: nothing is left out, and nothing is followed.
    let open = Closed::of(&[]);
    assert!(open.keeps_none());
    let mut plain_world = Inside::new(&open);
    plain_world.seed(&tree);
    assert_eq!(plain_world.apply_about(&written), None);
    assert!(!plain_world.writes_kept(&both));
    assert_eq!(plain_world.told_kept(&both, None), Some(both));
    assert!(plain_world.parent.is_empty(), "nothing followed");
    assert!(open.kept_from(&tree, None, thing).is_empty());
    assert!(!Withhold::new(open).withholds_record(&tree, None, &record(&[30])));
}

#[test]
/// A node's record rewritten for a field that names a hidden thing keeps the node's field of tiles, which is an
/// index of blocks and no record with fields of its own: a Soul whose ground were rewritten so had no ground.
fn a_record_rewritten_for_a_name_keeps_the_nodes_field_of_tiles() {
    use replica::tree::BIG_FIELD;
    let h = header().beginning(1).unwrap();
    let zone = h.zone;
    let id = |n: u64| Id::new(zone.scope(), 10_197_000 + n).unwrap();
    let (ground, thing) = (id(1), id(2));
    let mut replica = replica::apply::Replica::start(h.stored()).unwrap();
    let tree = replica.tree_for_seal();
    let tile = |k: u64| {
        let rows = vec![k as u8; 2_000];
        Value::Array(vec![
            Value::Uint(k % 8),
            Value::Uint(k / 8),
            Value::Bytes(rows),
        ])
    };
    let names = |n: u64| Value::Array((0..n).map(|_| thing.to_value()).collect());
    let mut made = make(ground, BOX, pose(zone, None));
    if let Change::Create { fields, .. } = &mut made {
        fields.insert(25, Value::Array((0..64).map(tile).collect()));
        fields.insert(26, names(1));
        // One of the same size that names the thing in every row: its record is rewritten.
        fields.insert(27, names(4_000));
    }
    tree.apply(&h, &part(&h, tree.next(), vec![changes(zone, vec![made])]))
        .unwrap();
    let sealed = tree.seal().unwrap();
    let all: BTreeMap<Vec<u8>, Vec<u8>> = sealed
        .nodes
        .iter()
        .map(|(h, b)| (h.to_bytes(), b.clone()))
        .collect();
    let at = sealed.ids.iter().position(|i| *i == (ground, 0)).unwrap();
    let Value::Map(mut m) = decode(&sealed.nodes[at].1).unwrap().value else {
        panic!("a record is a map")
    };
    let tiles = |m: &BTreeMap<u64, Value>| replica::sync::big_field(m, 25).map(<[u8]>::to_vec);
    let was = tiles(&m).expect("a record of its own");
    assert!(encode(&names(4_000)).unwrap().len() >= BIG_FIELD);
    let mut out = Redaction::default();
    let left_out = unnamed(
        &mut m,
        &[thing].into(),
        &mut |h| all.get(h).cloned(),
        &mut out,
    );
    assert_eq!(left_out, Vec::<Vec<u8>>::new());
    assert_eq!(tiles(&m), Some(was));
    let small = |m: &BTreeMap<u64, Value>| match m.get(&6) {
        Some(Value::Map(f)) => f.get(&26).cloned(),
        _ => None,
    };
    assert!(small(&m).is_none_or(|v| !replica::unnamed::names(&v, &|i| i == thing)));
}

#[test]
/// A kind a creator defines in the world: a field that is everyone's is told to everyone; once a revision of the
/// kind keeps it, the field is kept, for a thing made before that revision too.
fn a_creators_kind_keeps_what_a_written_rule_says_for_things_made_before_it_too() {
    use replica::kinds::defined;
    let h = header();
    let zone = h.zone;
    let id = |n: u64| Id::new(zone.scope(), 9_600_000 + n).unwrap();
    let (first, second, thing) = (id(1), id(2), id(3));
    let record = |audience: &str| {
        let coins = format!(
            r#""coins":{{"n":28,"type":"int","unit":"count","default":0,"min":0,"max":99{audience}}}"#
        );
        let head = r#"{"format":"souls-entry/1","kind":"garden:purse","owner":"thing","state":{"#;
        let tail = r#"},"geometry":{"bounds_mm":[200,200,200]},"text":{"name":"purse"}}"#;
        format!("{head}{coins}{tail}")
    };
    let unwritten = record(r#","audience":{"rule":"everyone"}"#);
    let owners = record(r#","audience":{"rule":"owner"}"#);
    let define = |node, record: &str| Change::Create {
        node,
        kind: Name::new(&defined::kind().0).unwrap(),
        pose: pose(zone, None),
        audience: Audience::Everyone,
        fields: [(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))].into(),
    };
    let full = defined::read(unwritten.as_bytes(), &|_| false)
        .unwrap()
        .full;
    let make = Change::Create {
        node: thing,
        kind: Name::new(&full).unwrap(),
        pose: pose(zone, None),
        audience: Audience::Everyone,
        fields: [(28, Value::Uint(1))].into(),
    };
    let set = changes(
        thing,
        vec![Change::Set {
            node: thing,
            field: 28,
            to: Value::Uint(2),
            by: None,
        }],
    );
    let (defined_first, made) = (
        changes(zone, vec![define(first, &unwritten)]),
        changes(zone, vec![make]),
    );
    let revised = changes(zone, vec![define(second, &owners)]);
    // The entries sent, and the public's.
    let mut inside = Inside::new(&Closed::default());
    inside.apply_about(&defined_first);
    inside.apply_about(&made);
    assert!(!inside.writes_kept(&set), "everyone's");
    assert_eq!(inside.told_kept(&made, None), Some(made.clone()));
    inside.apply_about(&revised);
    assert!(inside.writes_kept(&set), "a rule written since");
    assert_eq!(inside.told_kept(&set, None), None, "a thing made before it");
    // The sync copies' table.
    let mut closed = Closed::default();
    learn_entry(&mut closed.kept, None, &defined_first);
    assert!(closed.keeps_none(), "everyone's");
    learn_entry(&mut closed.kept, None, &revised);
    assert!(
        closed
            .kept_of("garden:purse")
            .is_some_and(|f| f.contains_key(&28))
    );
}
