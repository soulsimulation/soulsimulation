//! 0.133 R4, the give (the smallest part of E24, #2793): a held book offered to another Soul and accepted ends in a
//! free hand of the one who accepted, and the offer ends; at the accept the world checks again that the
//! giver still holds it (`give.not-held`), that the two stand within reach on one floor (`give.too-far`), and that the
//! taker has a free hand (`give.no-free-hand`), and a refused accept leaves the offer open. `cargo test -p sim give`.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
use replica::encode::Value;
use replica::host::F_TURNED_TO;
use replica::ids::Id;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::Audience;

use super::{BOOK, CHAIR, PAIR, World, crew, family, header, n, part, rules, spot, world};
use crate::activity::Activities;
use crate::activity::offer::{ASK_AGAIN, GIVEN, TURNED_FOR};
use crate::slots::hands::{hands, transfer};

impl World {
    /// A new book, in hand `hand` (0 or 1) of body `who`, written by the world.
    pub(super) fn hold(&mut self, who: usize, hand: usize) -> Id {
        let book = self.mint.mint().expect("an id");
        let slot = hands(&family())[hand].slot;
        let change = Change::Create {
            node: book,
            kind: n(BOOK),
            pose: Pose {
                frame: Frame {
                    node: self.bodies[who],
                    slot: Some(slot),
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        self.write(self.bodies[who], change);
        book
    }

    /// `change`, written by the world on `node`.
    fn write(&mut self, node: Id, change: Change) {
        let at = self.tree.to_state().next;
        let effect = Effect {
            envelope: Envelope {
                sequence: at,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let header = header(self.root);
        self.tree
            .commit(&header, &part(&header, &[effect]), &rules(&self.souls))
            .expect("written");
        self.acts.next = self.tree.to_state().next;
    }

    /// Soul `who` offers `book` to body `to`, as a give of the pair kind.
    fn give(
        &mut self,
        who: usize,
        to: usize,
        book: Id,
        at: Micros,
    ) -> Result<Id, replica::effects::Refusal> {
        let ask = self.ask(who, at);
        let (body, asked) = (self.bodies[who], BTreeSet::from([self.bodies[to]]));
        self.acts.offer(
            &mut self.tree,
            &mut self.mint,
            &mut self.due,
            ask,
            body,
            &n(PAIR),
            &n("test:first"),
            self.root,
            asked,
            Some(book),
        )
    }

    fn take(&mut self, who: usize, offer: Id, at: Micros) -> Result<Id, replica::effects::Refusal> {
        let ask = self.ask(who, at);
        let body = self.bodies[who];
        self.acts.accept(
            &mut self.tree,
            &mut self.mint,
            &mut self.c,
            &mut self.due,
            ask,
            body,
            offer,
        )
    }

    /// The world's effects, committed in one part, each written by its node: `(node, audience, body)`.
    fn commit(&mut self, entries: Vec<(Id, Audience, Body)>) {
        let next = self.tree.to_state().next;
        let effects: Vec<Effect> = entries
            .into_iter()
            .enumerate()
            .map(|(k, (node, audience, body))| Effect {
                envelope: Envelope {
                    sequence: next + k as u64,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node,
                },
                body,
                events: None,
                rest: Rest::new(),
            })
            .collect();
        let header = header(self.root);
        self.tree
            .commit(&header, &part(&header, &effects), &rules(&self.souls))
            .expect("committed");
        self.acts.next = self.tree.to_state().next;
    }

    /// Body `who` stood `x` µm east of the ground's origin.
    fn stand_at(&mut self, who: usize, x: i64) {
        let (body, root) = (self.bodies[who], self.root);
        let frame = Frame {
            node: root,
            slot: None,
        };
        let pose = Pose {
            frame,
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: root,
                height: 0,
            },
        };
        let change = Change::Reparent {
            node: body,
            from: frame,
            pose,
        };
        self.commit(vec![(
            body,
            Audience::Everyone,
            Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
        )]);
    }

    /// Body `who` seated in a new chair standing `x` µm east of the ground's origin, or, when `deeper`, in a chair
    /// standing in another chair there (a floor above the ground's).
    fn seat_at(&mut self, who: usize, x: i64, deeper: bool) {
        let chair = if deeper {
            let under = self.chair(self.root, x);
            self.chair(under, 0)
        } else {
            self.chair(self.root, x)
        };
        let to = Frame {
            node: chair,
            slot: Some(1),
        };
        let id = self.mint.mint().expect("an id");
        let header = header(self.root);
        let moved = transfer(&header, self.bodies[who], Audience::Everyone, to, id);
        self.commit(moved.to_vec());
    }

    /// A new chair standing on `on`, `x` µm east of its origin: its slot 450 mm up and 200 mm east of its middle.
    fn chair(&mut self, on: Id, x: i64) -> Id {
        let chair = self.mint.mint().expect("an id");
        let slots = Value::Array(vec![Value::Array(
            [1, 200, 450, 0].map(Value::Uint).to_vec(),
        )]);
        let made = Change::Create {
            node: chair,
            kind: n(CHAIR),
            pose: Pose {
                frame: Frame {
                    node: on,
                    slot: None,
                },
                position: Vec3::new(x, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: on,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(crate::ground::scene::F_SLOTS, slots)]),
        };
        self.commit(vec![(
            on,
            Audience::Everyone,
            Body::Changes(vec![ChangeRec {
                change: made,
                rest: Rest::new(),
            }]),
        )]);
        chair
    }

    /// The body and slot that hold `thing`.
    fn held_by(&self, thing: Id) -> (Option<Id>, Option<u64>) {
        let n = self
            .tree
            .handle(thing)
            .and_then(|h| self.tree.node(h))
            .expect("the thing");
        (n.parent(), n.slot())
    }
}

#[test]
fn a_book_given_and_accepted_ends_in_the_takers_free_hand() {
    let mut w = world(2, 41);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let before = w.acts.stream.len();
    assert_eq!(w.take(1, offer, 2_000).expect("accepted"), offer);
    let (parent, slot) = w.held_by(book);
    assert_eq!(parent, Some(w.bodies[1]), "in the taker's hand");
    assert_eq!(slot, Some(hands(&family())[0].slot), "its first free hand");
    // The transfer's leave and arrive (one part, as a hand's take), then the offer's end with the given event.
    let part = &w.acts.stream[before..];
    println!("give: {} effects", part.len());
    assert_eq!(part.len(), 3);
    assert!(
        part[..2]
            .iter()
            .all(|e| matches!(e.body, Body::Transfer(_))),
        "the transfer first"
    );
    let event = part[2]
        .events
        .as_ref()
        .and_then(|e| e.first())
        .expect("an event");
    assert_eq!(event.name.as_str(), GIVEN);
    assert!(
        w.tree.handle(offer).is_none(),
        "a give makes no activity node"
    );
    assert_eq!(
        w.take(1, offer, 3_000).expect_err("answered").name,
        "offer-missing",
        "a give is accepted once"
    );
}

#[test]
fn refused_by_name_and_the_offer_stays_open() {
    // Too far: bodies 0 and 2 stand 2 m apart.
    let mut w = world(3, 42);
    let book = w.hold(0, 0);
    let offer = w.give(0, 2, book, 1_000).expect("offered");
    assert_eq!(
        w.take(2, offer, 2_000).expect_err("too far").name,
        "give.too-far"
    );
    assert_eq!(w.held_by(book).0, Some(w.bodies[0]), "still the giver's");
    // No free hand: the taker holds a book in each hand; the offer stays open, and after a hand is free it goes.
    let mut w = world(2, 43);
    let book = w.hold(0, 0);
    let full = [w.hold(1, 0), w.hold(1, 1)];
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    assert_eq!(
        w.take(1, offer, 2_000).expect_err("hands full").name,
        "give.no-free-hand"
    );
    assert_eq!(w.held_by(book).0, Some(w.bodies[0]));
    assert_eq!(w.held_by(full[0]).0, Some(w.bodies[1]));
    // Not held: offering what another holds, and accepting once the giver no longer holds it.
    let mut w = world(2, 44);
    let book = w.hold(0, 0);
    assert_eq!(
        w.give(1, 0, book, 1_000).expect_err("not held").name,
        "give.not-held"
    );
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let other = w.give(0, 1, book, 1_100).expect("offered twice");
    w.take(1, offer, 2_000).expect("the first accepted");
    assert_eq!(
        w.take(1, other, 2_100).expect_err("gone").name,
        "give.not-held"
    );
}

/// P4b: a give out of reach says how far the two are and how far a give reaches, to one decimal (1.905 m reads 1.9).
#[test]
fn too_far_says_how_far() {
    let mut w = world(2, 45);
    w.stand_at(1, 1_905_000);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let r = w.take(1, offer, 2_000).expect_err("too far");
    assert_eq!(r.name, "give.too-far");
    assert!(
        r.detail.ends_with("is 1.9 m away; a give reaches 1.5 m"),
        "{}",
        r.detail
    );
}

/// P4b: a taker seated in a chair on the giver's floor is measured where it sits (its slot's point included): 1.0 m
/// away it takes the book, 1.6 m away it is refused, saying so; 1.0 m away in a chair standing in another chair (a
/// floor above the giver's), it is refused.
#[test]
fn a_seated_taker_within_reach_takes_it() {
    let mut w = world(2, 46);
    w.seat_at(1, 800_000, false);
    assert_eq!(
        w.held_by(w.bodies[1]).1,
        Some(1),
        "seated in the chair's slot"
    );
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    w.take(1, offer, 2_000)
        .expect("a seated taker 1.0 m away takes it");
    assert_eq!(
        w.held_by(book).0,
        Some(w.bodies[1]),
        "in the seated taker's hand"
    );
    let mut w = world(2, 47);
    w.seat_at(1, 1_400_000, false);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let r = w.take(1, offer, 2_000).expect_err("too far");
    assert_eq!(r.name, "give.too-far");
    assert!(r.detail.contains("is 1.6 m away"), "{}", r.detail);
    assert_eq!(w.held_by(book).0, Some(w.bodies[0]), "still the giver's");
    let mut w = world(2, 48);
    w.seat_at(1, 800_000, true);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let r = w.take(1, offer, 2_000).expect_err("another floor");
    assert_eq!(r.name, "give.too-far");
    assert!(r.detail.contains("is not on the floor"), "{}", r.detail);
}

/// #8844: a taker seated in a place its thing lists no point for (a stage turned a quarter, its place 2 m from its
/// origin) is measured where the world's entries put it: 1.0 m from the giver it takes the book (on main, refused
/// `give.too-far`, its place not known); with no entry to say where, it is refused, saying it is not on the floor.
#[test]
fn i8844_a_taker_seated_where_the_entries_put_it_takes_it() {
    let turned = Quat::from_yaw_mdeg(90_000).expect("a quarter");
    let local = Vec3::new(0, 450_000, 2_000_000);
    let off = turned.rotate(local).expect("turned");
    let stage_at = 1_000_000 - off.x;
    let staged = |seed: u8, given: bool| {
        let mut w = world(2, seed);
        let stage = w.mint.mint().expect("an id");
        let made = Change::Create {
            node: stage,
            kind: n(CHAIR),
            pose: Pose {
                frame: Frame {
                    node: w.root,
                    slot: None,
                },
                position: Vec3::new(stage_at, 0, -off.z),
                orientation: turned,
                support: Support::Surface {
                    surface: w.root,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let root = w.root;
        w.commit(vec![(
            root,
            Audience::Everyone,
            Body::Changes(vec![ChangeRec {
                change: made,
                rest: Rest::new(),
            }]),
        )]);
        let id = w.mint.mint().expect("an id");
        let to = Frame {
            node: stage,
            slot: Some(1),
        };
        let moved = transfer(&header(w.root), w.bodies[1], Audience::Everyone, to, id);
        w.commit(moved.to_vec());
        if given {
            w.acts.slot_points = Some(std::sync::Arc::new(move |_: &Tree, thing, slot| {
                (thing == stage && slot == 1).then_some(crate::setdown::Given {
                    at: local,
                    stand: local,
                })
            }));
        }
        w
    };
    let mut w = staged(60, true);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    w.take(1, offer, 2_000)
        .expect("a taker seated 1.0 m away where the entries put it takes it");
    assert_eq!(
        w.held_by(book).0,
        Some(w.bodies[1]),
        "in the seated taker's hand"
    );
    let mut w = staged(61, false);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let r = w.take(1, offer, 2_000).expect_err("its place not known");
    assert_eq!(r.name, "give.too-far");
    assert_eq!(w.held_by(book).0, Some(w.bodies[0]), "still the giver's");
}

/// #8867: a give accepted and then refused where it is written (nothing of it written) keeps its offer as it was: the
/// book stays in the giver's hand and the offer is accepted again. Once the give is written the offer is over.
#[test]
fn i8867_a_give_refused_where_it_is_written_keeps_its_offer() {
    let mut w = world(2, 45);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let before = w.tree.frozen();
    let ask = w.ask(1, 2_000);
    let body = w.bodies[1];
    let accepted = w.acts.accept(
        &mut w.tree,
        &mut w.mint,
        &mut w.c,
        &mut w.due,
        ask,
        body,
        offer,
    );
    assert_eq!(accepted.expect("accepted"), offer);
    // Refused where it is written: the tree as it was, and the offer put back.
    w.tree = before;
    w.acts.next = w.tree.to_state().next;
    w.acts
        .give_unwritten(&mut w.due, ask.intent)
        .expect("the offer kept");
    assert_eq!(w.held_by(book).0, Some(w.bodies[0]), "still the giver's");
    assert_eq!(w.take(1, offer, 3_000).expect("accepted again"), offer);
    assert_eq!(w.held_by(book).0, Some(w.bodies[1]), "in the taker's hand");
    // Written, the offer is over: no second accept.
    w.acts.gives_written(|_| false);
    let again = w.take(1, offer, 4_000).expect_err("over");
    println!("#8867 an accept after the give was written: {again:?}");
}

/// Who turns, and between whom, as [`Activities::turns`] says it once.
fn turning(w: &mut World) -> Vec<(Vec<Id>, Vec<Id>)> {
    let turns = w.acts.turns().into_iter();
    turns
        .map(|t| {
            assert_eq!(t.middle, None, "they face each other");
            (t.bodies, t.members)
        })
        .collect()
}

/// #11243: the two of a give turn to each other, once, and only when the give is written: not as it is offered, not for a
/// yes that is refused, and not for one refused where it is written.
#[test]
fn i11243_a_give_that_is_written_turns_the_two_to_each_other() {
    let mut w = world(2, 61);
    let both = w.bodies.clone();
    w.hold(1, 0);
    w.hold(1, 1);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    w.acts.gives_written(|_| false);
    assert!(turning(&mut w).is_empty(), "offered: nobody turns");
    let r = w.take(1, offer, 2_000).expect_err("hands full");
    assert_eq!(r.name, "give.no-free-hand");
    w.acts.gives_written(|_| false);
    assert!(turning(&mut w).is_empty(), "refused: nobody turns");

    let mut w = world(2, 61);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    let ask = w.ask(1, 2_000);
    let intent = ask.intent;
    let body = w.bodies[1];
    let (tree, mint, c, due) = (&mut w.tree, &mut w.mint, &mut w.c, &mut w.due);
    w.acts
        .accept(tree, mint, c, due, ask, body, offer)
        .expect("accepted");
    w.acts.give_unwritten(&mut w.due, intent).expect("undone");
    w.acts.gives_written(|_| false);
    assert!(turning(&mut w).is_empty(), "not written: nobody turns");

    let mut w = world(2, 61);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    w.take(1, offer, 2_000).expect("accepted");
    assert!(turning(&mut w).is_empty(), "nor before it is written");
    w.acts.gives_written(|_| false);
    assert_eq!(turning(&mut w), [(both.clone(), both)]);
    assert!(turning(&mut w).is_empty(), "once");
}

/// #11243: one who is at something keeps its facing, and the other turns to it all the same: a taker whose one hand a
/// skill has, a taker in the middle of an act, and a giver who carries with a crew, whose roles say it is not turned.
#[test]
fn i11243_one_who_is_at_something_is_not_turned() {
    let mut w = world(2, 62);
    let both = w.bodies.clone();
    let book = w.hold(0, 0);
    let waves = replica::bodies::SkillShape {
        name: n("test:waves"),
        claims: vec![replica::bodies::Want::One(
            replica::bodies::Class::Manipulator,
        )],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    w.c.claim(both[1], &waves).expect("its hand is free");
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    w.take(1, offer, 2_000).expect("accepted");
    w.acts.gives_written(|_| false);
    assert_eq!(turning(&mut w), [(vec![both[0]], both)]);

    let mut w = world(2, 64);
    let (giver, taker) = (w.bodies[0], w.bodies[1]);
    let book = w.hold(0, 0);
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    w.take(1, offer, 2_000).expect("accepted");
    w.acts.gives_written(|b| b == taker);
    assert_eq!(turning(&mut w), [(vec![giver], vec![giver, taker])]);

    let mut w = world(3, 63);
    let next = w.tree.to_state().next;
    w.acts = Activities::new(header(w.root), rules(&w.souls), next, vec![crew(6)]);
    w.pair(0, 1, 1_000);
    assert!(turning(&mut w).is_empty(), "a crew is not turned");
    let two = w.bodies[1..].to_vec();
    let book = w.hold(1, 0);
    let offer = w.give(1, 2, book, 2_000).expect("offered");
    w.take(2, offer, 3_000).expect("accepted");
    w.acts.gives_written(|_| false);
    assert_eq!(turning(&mut w), [(vec![two[1]], two)]);
}

/// #12088: who is spoken to by name turns to who speaks, once for each line, and the speaker does not. Not one who does not
/// hear it, with a thing in a hand, whose hand a skill has, or in a started activity.
#[test]
fn i12088_who_is_spoken_to_by_name_turns_to_who_speaks() {
    let mut w = world(7, 65);
    let b = w.bodies.clone();
    assert_eq!(
        said(&mut w, b[0], b[1], 0),
        [(vec![b[1]], vec![b[0], b[1]])]
    );
    assert!(turning(&mut w).is_empty(), "once");
    assert_eq!(said(&mut w, b[0], b[4], 0).len(), 1, "4 m away");
    assert!(said(&mut w, b[0], b[5], 0).is_empty(), "5 m: not heard");
    assert!(said(&mut w, b[0], b[0], 0).is_empty(), "to itself");
    let nobody = w.mint.mint().expect("an id");
    assert!(said(&mut w, b[0], nobody, 0).is_empty(), "to nobody here");

    w.hold(1, 0);
    assert!(said(&mut w, b[0], b[1], 0).is_empty(), "it carries");
    assert_eq!(said(&mut w, b[1], b[2], 0).len(), 1, "a carrier speaks");

    let waves = replica::bodies::SkillShape {
        name: n("test:waves"),
        claims: vec![replica::bodies::Want::One(
            replica::bodies::Class::Manipulator,
        )],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    w.c.claim(b[3], &waves).expect("its hand is free");
    assert!(
        said(&mut w, b[0], b[3], 0).is_empty(),
        "its hand is at work"
    );

    w.pair(5, 6, 1_000);
    turning(&mut w);
    assert!(said(&mut w, b[4], b[5], 0).is_empty(), "in an activity");
}

/// `speaker` says a line to `to` by name at `at`: who turns for it.
fn said(w: &mut World, speaker: Id, to: Id, at: Micros) -> Vec<(Vec<Id>, Vec<Id>)> {
    word(w, speaker, to, at);
    turning(w)
}

/// It says it, and what the world is to write with the turn is written.
fn word(w: &mut World, speaker: Id, to: Id, at: Micros) {
    let reach = crate::speech::LEAVE;
    let turned = w.acts.spoken_to(&w.tree, &w.c, (speaker, to), reach, at);
    if let Some(what) = turned {
        w.write(
            to,
            Change::Set {
                node: to,
                field: F_TURNED_TO,
                to: what,
                by: None,
            },
        );
    }
}

/// #12088: nobody spins at every word. Who turned to one who spoke stays so for three seconds, whoever else speaks, unless
/// they were turned from there; who they turned to has them turn again at once. A turn of less than half a radian is
/// left to the head.
#[test]
fn i12088_who_turned_to_one_stays_so_for_a_while() {
    let mut w = world(3, 66);
    let [left, me, right] = [w.bodies[0], w.bodies[1], w.bodies[2]];
    let to = |k: usize| crate::controller::facing_toward(spot(1), spot(k)).expect("a way");
    let across = Quat::from_yaw_mdeg(90_000).expect("a turn");
    w.c.face(me, to(2)).expect("it stands");
    assert!(said(&mut w, right, me, 0).is_empty(), "it faces them");

    w.c.face(me, across).expect("it stands");
    word(&mut w, left, me, 10);
    word(&mut w, right, me, 10);
    let both = [(vec![me], vec![left, me])];
    assert_eq!(turning(&mut w), both, "to the first of one tick");
    w.c.face(me, to(0)).expect("turned");
    let last = 10 + TURNED_FOR - 1;
    assert!(said(&mut w, right, me, last).is_empty(), "it stays so");
    assert_eq!(said(&mut w, right, me, last + 1).len(), 1, "then not");
    w.c.face(me, to(2)).expect("turned");
    let soon = last + 2;
    assert!(said(&mut w, left, me, soon).is_empty(), "again it stays");
    w.c.face(me, to(0)).expect("turned by something else");
    assert_eq!(said(&mut w, right, me, soon).len(), 1, "the one it is with");
    assert!(said(&mut w, left, me, soon).is_empty(), "it faces them");
    w.c.face(me, across).expect("turned by something else");
    assert_eq!(said(&mut w, left, me, soon + 1).len(), 1, "no hold left");

    let way = to(0);
    for (mdeg, turns) in [(27_000, 0), (30_000, 1), (-27_000, 0), (-30_000, 1)] {
        let mut w = world(2, 67);
        let (from, me) = (w.bodies[0], w.bodies[1]);
        let by = Quat::from_yaw_mdeg(mdeg).expect("a turn");
        w.c.face(me, way.then(by).expect("a facing")).expect("so");
        assert_eq!(said(&mut w, from, me, 0).len(), turns, "{mdeg} off");
    }
}

/// #10932: whom a step of an activity may ask for its actor. Not one with whom a give is open, whichever of the two asked;
/// not one who said no to that giver, or let its give lapse, for a minute after; another giver may ask it all the same,
/// and a Soul's own give is never held back.
#[test]
fn i10932_a_step_leaves_alone_whoever_did_not_want_the_last_one() {
    let mut w = world(3, 62);
    let [a, b, c] = [0, 1, 2].map(|k| w.bodies[k]);
    let may = |w: &World, giver: Id, at: Micros| {
        w.acts.may_be_handed(giver, BTreeSet::from([a, b, c]), at)
    };
    let book = w.hold(0, 0);
    let theirs = w.hold(1, 0);
    assert_eq!(may(&w, a, 1_000), BTreeSet::from([b, c]), "never itself");
    let offer = w.give(0, 1, book, 1_000).expect("offered");
    assert_eq!(may(&w, a, 2_000), BTreeSet::from([c]), "one is open");
    assert_eq!(may(&w, b, 2_000), BTreeSet::from([c]), "nor the other way");
    assert_eq!(may(&w, c, 2_000), BTreeSet::from([a, b]));

    let ask = w.ask(1, 3_000);
    w.acts
        .decline(&mut w.tree, &mut w.due, ask, b, offer)
        .expect("declined");
    let again = 3_000 + ASK_AGAIN;
    assert_eq!(may(&w, a, again - 1), BTreeSet::from([c]), "it said no");
    assert_eq!(may(&w, b, 4_000), BTreeSet::from([a, c]), "it may ask");
    assert_eq!(may(&w, c, 4_000), BTreeSet::from([a, b]), "another may");
    assert_eq!(may(&w, a, again), BTreeSet::from([b, c]), "a minute on");

    // A Soul's own give, within the minute; nobody answers it.
    w.give(0, 1, book, 5_000).expect("its own give is made");
    w.lapse_until(1_000_000_000);
    assert_eq!(w.held_by(book).0, Some(a), "the giver's all along");
    assert_eq!(w.held_by(theirs).0, Some(b));
    let lapsed = (w.acts.stream.iter())
        .filter_map(|e| Some((e.envelope.at, e.events.as_ref()?.first()?.name.clone())))
        .find(|(_, n)| n.as_str() == replica::activity::OFFER_LAPSED)
        .expect("lapsed")
        .0;
    let until = lapsed + ASK_AGAIN;
    assert_eq!(may(&w, a, until - 1), BTreeSet::from([c]), "it let it lie");
    assert_eq!(may(&w, a, until), BTreeSet::from([b, c]));
}

/// #10932: a give whose entries are refused where they are written was told to nobody, so there is none; one that was
/// written stays, whatever its act writes later.
#[test]
fn i10932_a_give_that_was_not_written_is_none() {
    let mut w = world(2, 63);
    let book = w.hold(0, 0);
    let before = w.tree.frozen();
    let next = w.acts.next;
    let gives = |w: &mut World, at: Micros| {
        let ask = w.ask(0, at);
        let (body, asked) = (w.bodies[0], BTreeSet::from([w.bodies[1]]));
        let offer = w.acts.offer(
            &mut w.tree,
            &mut w.mint,
            &mut w.due,
            ask,
            body,
            &n(PAIR),
            &n("test:first"),
            w.root,
            asked,
            Some(book),
        );
        (ask.intent, offer.expect("offered"))
    };
    let (act, offer) = gives(&mut w, 1_000);
    w.tree = before;
    w.acts.next = next;
    w.acts.give_unwritten(&mut w.due, act).expect("forgotten");
    assert_eq!(
        w.take(1, offer, 2_000).expect_err("there is none").name,
        "offer-missing"
    );
    assert!(w.due.fire(1_000_000_000).is_none(), "nor does it lapse");
    let to = BTreeSet::from([w.bodies[1]]);
    assert_eq!(w.acts.may_be_handed(w.bodies[0], to.clone(), 2_000), to);

    let (act, offer) = gives(&mut w, 3_000);
    w.acts.gives_written(|_| false);
    w.acts.give_unwritten(&mut w.due, act).expect("kept");
    assert_eq!(w.take(1, offer, 4_000).expect("accepted"), offer);
    assert_eq!(w.held_by(book).0, Some(w.bodies[1]));
}
