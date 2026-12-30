//! 0.134 T1 (#3891), touch by offer and accept: a role may name a move, and when an activity of that kind starts each
//! member aims its role's move at the other through [`super::Activities::aim`]; the moves' records go out as a form's
//! (`souls:form-move`). An accepted handshake writes both moves with their contacts within 50 ms of each other; a
//! declined or lapsed offer moves nobody; a third Soul's aim at a member is refused `target-outside-activity`.
//! `cargo test -p sim together -- --nocapture`.

use std::collections::BTreeSet;

use replica::bodies::{Class, Want};
use replica::effects::{Refusal, read_id};
use replica::encode::Value;
use replica::ids::Id;
use replica::moves::Move;
use replica::time::{Mapping, Micros, Tempo, TickRate, Timeline};

use super::{Activities, Near, PAIR, World, header, moves, n, pair, rules, world};

/// The pair's proposal lasts a minute.
const LASTS: Micros = 60_000_000;

/// A handshake as the engine reads it: a fixture move of one hand, named and reaching as content's does (B2's).
fn handshake() -> Move {
    let mut mv = moves()
        .into_iter()
        .find(|m| m.claims == vec![Want::One(Class::Manipulator)])
        .expect("a move of one hand");
    mv.name = n("souls:handshake");
    mv.contact = n("souls:hand-right");
    mv
}

/// Holding a hand (0.134 T2): the handshake's one hand, its last phase held until released (B's `hold_hand`).
fn hold_hand() -> Move {
    let mut mv = handshake();
    mv.name = n("souls:hold_hand");
    mv.contact = n("souls:hand-left");
    mv.phases.last_mut().expect("a phase").held = true;
    mv
}

/// A wave as content's: turned to the other, touching nobody.
fn wave() -> Move {
    let mut mv = handshake();
    mv.name = n("souls:wave");
    mv.effector = replica::moves::Effector::Aim;
    mv.contact = n("souls:surface");
    mv
}

/// `mv` under the name `name`, lasting `us` in all.
fn lasting(mut mv: Move, name: &str, us: Micros) -> Move {
    mv.name = n(name);
    let each = us / mv.phases.len() as Micros;
    mv.phases.iter_mut().for_each(|p| p.length = each);
    mv.phases.last_mut().expect("a phase").length += us % each;
    mv
}

/// Two for a round (#11547): a nod of one second, turned to another as a wave is, and a bow of two, made with one's own
/// body.
fn nod() -> Move {
    lasting(wave(), "souls:nod", 1_000_000)
}

fn bow() -> Move {
    lasting(clap(), "souls:bow", 2_000_000)
}

/// A clap as content's, half a second longer than the others: with one's own hands, so its entry names no point of another.
fn clap() -> Move {
    let mut mv = hand_handshake();
    mv.name = n("souls:clap");
    mv.contact = n("souls:surface");
    mv.phases.last_mut().expect("a phase").length += 500_000;
    mv
}

/// `k` bodies whose pair's first role makes the movements `one`, in order, and its second `other` (#10932).
fn in_order(k: usize, seed: u8, one: &[&str], other: &[&str]) -> World {
    let mut w = world(k, seed);
    let mut kind = pair();
    for (r, list) in kind.roles.iter_mut().zip([one, other]) {
        let mut list = list.iter().map(|m| n(m));
        r.mv = list.next();
        r.then = list.collect();
    }
    w.acts = Activities::new(
        header(w.root),
        rules(&w.souls),
        w.tree.to_state().next,
        vec![kind],
    );
    w
}

/// `k` bodies whose pair's roles each name the handshake.
fn touching(k: usize, seed: u8) -> World {
    with_move(k, seed, "souls:handshake")
}

/// `k` bodies whose pair's roles each name move `mv`.
fn with_move(k: usize, seed: u8, mv: &str) -> World {
    let mut w = world(k, seed);
    let mut kind = pair();
    for r in &mut kind.roles {
        r.mv = Some(n(mv));
    }
    w.acts = Activities::new(
        header(w.root),
        rules(&w.souls),
        w.tree.to_state().next,
        vec![kind],
    );
    w
}

impl World {
    /// Soul `who` offers the pair, in its first role, to body `to`.
    fn offer_to(&mut self, who: usize, to: usize, at: Micros) -> Id {
        let ask = self.ask(who, at);
        let (body, asked) = (self.bodies[who], BTreeSet::from([self.bodies[to]]));
        self.acts
            .offer(
                &mut self.tree,
                &mut self.mint,
                &mut self.due,
                ask,
                body,
                &n(PAIR),
                &n("test:first"),
                self.root,
                asked,
                None,
            )
            .expect("offered")
    }

    /// The roles' moves of what started, aimed as the engine aims them after each act.
    fn begin(&mut self, at: Micros) -> Vec<(Id, Refusal)> {
        self.acts.begin_moves(
            &mut self.tree,
            &mut self.c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            &[handshake(), hold_hand(), wave(), clap(), nod(), bow()],
            &Near,
            &Timeline::start(
                Mapping::new(0, 0, 1, 1).expect("rate one"),
                TickRate::new(0, 0, 20).expect("20 a second"),
                Tempo::per_minute(0, 0, 120).expect("120 a minute"),
            )
            .expect("a line"),
            at,
        )
    }

    /// Each `souls:form-move` written: the body and how its move ended, if it has (`released`).
    fn endings(&self) -> Vec<(Id, Option<String>)> {
        self.acts
            .stream
            .iter()
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == "souls:form-move")
            .map(|ev| {
                let Value::Map(r) = &ev.fields[&3] else {
                    panic!("a move record")
                };
                let how = match r.get(&9) {
                    Some(Value::Map(e)) => match e.get(&2) {
                        Some(Value::Bytes(b)) => {
                            Some(String::from_utf8(b.clone()).expect("a name"))
                        }
                        other => panic!("how it ended: {other:?}"),
                    },
                    _ => None,
                };
                (read_id(&ev.fields[&2]).expect("a body"), how)
            })
            .collect()
    }

    /// Each `souls:form-move` written: the body and its move's contact time.
    fn touches(&self) -> Vec<(Id, Micros)> {
        let time = |v: &Value| match v {
            Value::Uint(t) => *t as Micros,
            _ => panic!("a time after the world began"),
        };
        self.acts
            .stream
            .iter()
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == "souls:form-move")
            .map(|ev| {
                let body = read_id(&ev.fields[&2]).expect("a body");
                let Value::Map(r) = &ev.fields[&3] else {
                    panic!("a move record")
                };
                let Some(Value::Array(ends)) = r.get(&8) else {
                    panic!("its phase ends")
                };
                (body, time(&ends[0]))
            })
            .collect()
    }
}

#[test]
fn t1_an_accepted_handshake_writes_both_moves_touching_together() {
    let mut w = touching(3, 0x71);
    let (b0, b1, b2) = (w.bodies[0], w.bodies[1], w.bodies[2]);
    let offer = w.offer_to(0, 1, 1_000);
    assert!(w.begin(1_000).is_empty());
    assert!(w.touches().is_empty(), "an offer alone moves nobody");
    let ask = w.ask(1, 2_000);
    let pair = w
        .acts
        .accept(
            &mut w.tree,
            &mut w.mint,
            &mut w.c,
            &mut w.due,
            ask,
            b1,
            offer,
        )
        .expect("accepted");
    assert!(w.acts.started(pair), "the handshake started at the accept");
    let refused = w.begin(2_000);
    assert!(refused.is_empty(), "{refused:?}");
    let touches = w.touches();
    let bodies: BTreeSet<Id> = touches.iter().map(|t| t.0).collect();
    assert_eq!(bodies, BTreeSet::from([b0, b1]), "both members move");
    let (a, b) = (touches[0].1, touches[1].1);
    assert!((a - b).abs() <= 50_000, "contacts {a} and {b} µs");

    // A third Soul's aim at a member is refused, and changes nothing.
    let written = w.acts.stream.len();
    let r = w
        .acts
        .aim(
            &mut w.c,
            &mut w.moves,
            &mut w.due,
            &mut w.mint,
            &Near,
            b2,
            &handshake(),
            b0,
            3_000,
        )
        .expect_err("outside the activity");
    assert_eq!(r.name, "target-outside-activity");
    assert_eq!(w.acts.stream.len(), written);

    // The moves end, and the touch ends with them: both members leave it, and both are held by nothing.
    let _ = w.run(LASTS);
    assert!(w.moves.is_empty(), "both moves ended");
    let refused = w.acts.finish(
        &mut w.tree,
        &mut w.c,
        &mut w.moves,
        &mut w.due,
        &mut w.mint,
        LASTS,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert!(w.acts.members(pair).is_none(), "the touch ended");
    assert!(w.free(b0) && w.free(b1), "both arms free");
    let ask = w.ask(0, LASTS);
    w.acts
        .leave(
            &mut w.tree,
            &mut w.c,
            &mut w.moves,
            &mut w.due,
            &mut w.mint,
            ask,
            b0,
            pair,
        )
        .expect("a leave is always accepted");
    println!(
        "t1: an accepted handshake: both moves, contacts at {a} and {b} µs; a third Soul's aim refused"
    );
}

#[test]
fn t1_a_declined_or_lapsed_handshake_moves_nobody() {
    let mut w = touching(2, 0x72);
    let b1 = w.bodies[1];
    let offer = w.offer_to(0, 1, 1_000);
    let ask = w.ask(1, 2_000);
    w.acts
        .decline(&mut w.tree, &mut w.due, ask, b1, offer)
        .expect("declined");
    assert!(w.begin(2_000).is_empty());
    let _ = w.offer_to(0, 1, 3_000);
    while let Some(t) = w.due.fire(3_000 + LASTS + 1) {
        w.acts
            .lapse(&mut w.tree, &mut w.c, &mut w.due, &t)
            .expect("an offer's timer")
            .expect("lapsed");
    }
    assert!(w.begin(3_000 + LASTS + 1).is_empty());
    assert!(w.touches().is_empty(), "nobody moved");
    assert!(w.moves.is_empty());
    println!("t1: a declined and a lapsed handshake: no move written");
}

#[test]
fn t2_hands_held_while_both_stay_and_freed_when_either_leaves() {
    let mut w = with_move(2, 0x73, "souls:hold_hand");
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let offer = w.offer_to(0, 1, 1_000);
    let ask = w.ask(1, 2_000);
    let pair = w
        .acts
        .accept(
            &mut w.tree,
            &mut w.mint,
            &mut w.c,
            &mut w.due,
            ask,
            b1,
            offer,
        )
        .expect("accepted");
    let refused = w.begin(2_000);
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(w.touches().len(), 2, "both members hold a hand");
    // Long after the reach: no timer is left for the held moves, and both still hold.
    let _ = w.run(2_000 + LASTS);
    assert!(w.due.is_empty(), "a held move sets no timer");
    assert!(!w.moves.is_empty(), "both still hold");
    assert_eq!(w.acts.walk_leaves(&w.moves, b0), Some(pair));
    assert_eq!(w.acts.walk_leaves(&w.moves, b1), Some(pair));

    // Soul 1 leaves: both holds are released at once, each written again ended `released`, and both hands are free.
    let at = 3_000 + LASTS;
    let ask = w.ask(1, at);
    let let_go = w
        .acts
        .leave(
            &mut w.tree,
            &mut w.c,
            &mut w.moves,
            &mut w.due,
            &mut w.mint,
            ask,
            b1,
            pair,
        )
        .expect("a leave is always accepted");
    assert_eq!(let_go, at, "let go at once");
    assert!(w.moves.is_empty(), "both holds released");
    let released: BTreeSet<Id> = w
        .endings()
        .into_iter()
        .filter(|(_, how)| how.as_deref() == Some("released"))
        .map(|(b, _)| b)
        .collect();
    assert_eq!(released, BTreeSet::from([b0, b1]));
    assert!(w.free(b1), "the one who left holds nothing");
    assert_eq!(w.acts.walk_leaves(&w.moves, b0), None);
    println!(
        "t2: held past {LASTS} µs with no timer; one leave freed both hands, each written `released`"
    );
}

/// #11409: a touch of two is over as one of them leaves it, or walks off, while the moves run: both moves end then, written
/// so, and both begin another at once.
#[test]
fn i11409_a_touch_broken_off_ends_for_both() {
    let mut w = touching(2, 0x79);
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let greet = |w: &mut World, at: Micros| {
        let offer = w.offer_to(0, 1, at);
        let ask = w.ask(1, at);
        let pair = w
            .acts
            .accept(
                &mut w.tree,
                &mut w.mint,
                &mut w.c,
                &mut w.due,
                ask,
                b1,
                offer,
            )
            .expect("accepted");
        assert_eq!(w.acts.walk_leaves(&w.moves, b0), None, "no move runs yet");
        let refused = w.begin(at);
        assert!(refused.is_empty(), "{refused:?}");
        pair
    };
    let mut at = 1_000;
    for leaver in [0, 1] {
        let pair = greet(&mut w, at);
        let last = w.touches().split_off(w.touches().len() - 2);
        // Before the hands meet.
        let left = at + (last[0].1 - at) / 2;
        let _ = w.run(left);
        assert_eq!(w.acts.walk_leaves(&w.moves, b0), Some(pair));
        assert_eq!(w.acts.walk_leaves(&w.moves, b1), Some(pair));
        let before = w.endings().len();
        let ask = w.ask(leaver, left);
        let let_go = w
            .acts
            .leave(
                &mut w.tree,
                &mut w.c,
                &mut w.moves,
                &mut w.due,
                &mut w.mint,
                ask,
                [b0, b1][leaver],
                pair,
            )
            .expect("a leave is always accepted");
        assert_eq!(let_go, left, "let go at once");
        let ended: Vec<_> = w.endings().split_off(before);
        let released = |b| (b, Some("released".to_owned()));
        assert_eq!(
            ended.iter().cloned().collect::<BTreeSet<_>>(),
            BTreeSet::from([released(b0), released(b1)]),
            "both moves are written as ended, each once"
        );
        assert_eq!(ended.len(), 2);
        assert!(w.moves.is_empty() && w.acts.members(pair).is_none());
        assert!(w.free(b0) && w.free(b1), "both arms free");
        at = left + 1;
    }
    let pair = greet(&mut w, at);
    let _ = w.run(at + LASTS);
    let refused = w.acts.finish(
        &mut w.tree,
        &mut w.c,
        &mut w.moves,
        &mut w.due,
        &mut w.mint,
        at + LASTS,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert!(w.acts.members(pair).is_none(), "a whole one ends by itself");
    assert_eq!(w.endings().len(), 6 + 4, "and no end of it is written");
}

/// 0.135 R1, walking hand in hand: in a hold, the first member to walk leads (its walk does not let go), and the other
/// follows beside it, half a metre to its side, by its own order (`following`); the other's walk still lets go. A
/// restart ends the hold for both at its first tick (its hands came apart: moves are not stored), each member leaving
/// as its own leave would, so neither is kept in it and both are free.
#[test]
fn r1_the_first_to_walk_leads_the_other_walks_beside_and_a_restart_ends_the_hold() {
    let mut w = with_move(2, 0x74, "souls:hold_hand");
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let offer = w.offer_to(0, 1, 1_000);
    let ask = w.ask(1, 2_000);
    let pair = w
        .acts
        .accept(
            &mut w.tree,
            &mut w.mint,
            &mut w.c,
            &mut w.due,
            ask,
            b1,
            offer,
        )
        .expect("accepted");
    assert!(w.begin(2_000).is_empty());
    assert!(w.acts.following().is_empty(), "standing, nobody follows");
    assert!(w.acts.lead(&w.moves, b0), "the first to walk leads");
    assert!(w.acts.lead(&w.moves, b0), "and goes on leading");
    assert!(!w.acts.lead(&w.moves, b1), "the other does not lead");
    assert_eq!(
        w.acts.walk_leaves(&w.moves, b1),
        Some(pair),
        "the other's own walk lets go"
    );
    let soul1 = w.souls[1];
    assert_eq!(
        w.acts.following(),
        vec![(pair, b0, b1, soul1, Some(500_000))],
        "the other walks beside the leader, half a metre off"
    );

    // The restart: the tree from the log alone; a new controller, no moves, no timers.
    let header = w.acts.header.clone();
    let mut log = w.setup.clone();
    log.extend(w.acts.stream.iter().cloned());
    let mut tree = super::Tree::start(w.root, n(super::GROUND));
    tree.apply(&header, &super::part(&header, &log))
        .expect("the log replays");
    let mut c = super::controller(w.root, &w.bodies);
    let rules = w.acts.rules.clone();
    let mut kind = super::pair();
    for r in &mut kind.roles {
        r.mv = Some(n("souls:hold_hand"));
    }
    w.acts = Activities::restore(header, rules, vec![kind], &tree, &mut c).expect("restored");
    w.tree = tree;
    w.c = c;
    w.moves = super::Moves::new();
    w.due = super::DueList::new();
    assert!(w.acts.following().is_empty(), "no leader after a restart");
    assert!(w.acts.finishing(), "the hold ends at the first tick");
    let refused = w.acts.finish(
        &mut w.tree,
        &mut w.c,
        &mut w.moves,
        &mut w.due,
        &mut w.mint,
        10_000,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert!(w.acts.members(pair).is_none(), "the hold is over");
    for b in [b0, b1] {
        assert!(w.memberships(b).is_empty(), "{b:?} is in no hold");
        assert!(w.free(b), "{b:?} holds nothing");
    }
    println!(
        "r1: the first walker leads, the other follows 0.5 m beside; a restart ends the hold for both"
    );
}

/// #5608: a handshake as content's reads in worldd, reaching with its hand (`hand`) to the other's `hand_right`.
fn hand_handshake() -> Move {
    let mut mv = handshake();
    mv.effector = replica::moves::Effector::Held;
    mv
}

impl World {
    /// The hand each member's handshake took, by member, once an offer by 0 to 1 is accepted.
    fn handshake_hands(&mut self) -> Vec<String> {
        let (b0, b1) = (self.bodies[0], self.bodies[1]);
        let offer = self.offer_to(0, 1, 1_000);
        let ask = self.ask(1, 2_000);
        self.acts
            .accept(
                &mut self.tree,
                &mut self.mint,
                &mut self.c,
                &mut self.due,
                ask,
                b1,
                offer,
            )
            .expect("accepted");
        let refused = self.acts.begin_moves(
            &mut self.tree,
            &mut self.c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            &[hand_handshake()],
            &Near,
            &Timeline::start(
                Mapping::new(0, 0, 1, 1).expect("rate one"),
                TickRate::new(0, 0, 20).expect("20 a second"),
                Tempo::per_minute(0, 0, 120).expect("120 a minute"),
            )
            .expect("a line"),
            2_000,
        );
        assert!(refused.is_empty(), "{refused:?}");
        [b0, b1]
            .iter()
            .map(|b| {
                let ev = self
                    .acts
                    .stream
                    .iter()
                    .flat_map(|e| e.events.iter().flatten())
                    .find(|ev| {
                        ev.name.as_str() == "souls:form-move"
                            && read_id(&ev.fields[&2]).ok() == Some(*b)
                    })
                    .expect("its move");
                let Value::Map(r) = &ev.fields[&3] else {
                    panic!("a move record")
                };
                let Some(Value::Array(limbs)) = r.get(&4) else {
                    panic!("its limbs")
                };
                let hands: Vec<String> = limbs
                    .iter()
                    .filter_map(|l| match l {
                        Value::Bytes(b) => String::from_utf8(b.clone())
                            .ok()?
                            .strip_prefix("souls:hand-")
                            .map(str::to_owned),
                        _ => None,
                    })
                    .collect();
                assert_eq!(hands.len(), 1, "one hand: {limbs:?}");
                hands[0].clone()
            })
            .collect()
    }
}

/// #5608 for an activity's role moves: a handshake takes the declared right hand when it is empty, the empty left when
/// the right holds something, and with both hands full the hand it got before #5608 (the first free, the left).
#[test]
fn i5608_an_activity_handshake_takes_the_declared_hand_when_it_is_empty() {
    let mut w = touching(2, 0x58);
    assert_eq!(w.handshake_hands(), ["right", "right"], "both hands free");

    let mut w = touching(2, 0x58);
    w.hold(0, 1);
    assert_eq!(
        w.handshake_hands(),
        ["left", "right"],
        "a book in 0's right"
    );

    let mut w = touching(2, 0x58);
    w.hold(0, 0);
    w.hold(0, 1);
    // origin/main (5ed9aba6c) gives 0 the left here, as this does.
    assert_eq!(
        w.handshake_hands()[0],
        "left",
        "both of 0's hands full: as before #5608"
    );
}

impl World {
    /// Body 1 accepts the pair body 0 offers it, at 2 ms: the activity.
    fn paired_up(&mut self) -> Id {
        let offer = self.offer_to(0, 1, 1_000);
        let (ask, b1) = (self.ask(1, 2_000), self.bodies[1]);
        self.acts
            .accept(
                &mut self.tree,
                &mut self.mint,
                &mut self.c,
                &mut self.due,
                ask,
                b1,
                offer,
            )
            .expect("accepted")
    }

    /// Each move begun, in order: whose, which, at whom and when.
    fn begun_moves(&self) -> Vec<(Id, String, Id, u64)> {
        let events = self.acts.stream.iter().flat_map(|e| e.events.iter());
        events
            .flatten()
            .filter(|ev| ev.name.as_str() == "souls:form-move")
            .filter_map(|ev| {
                let Value::Map(r) = &ev.fields[&3] else {
                    panic!("a move record")
                };
                let (Value::Bytes(name), Value::Uint(start)) = (&r[&2], &r[&7]) else {
                    panic!("its name and start: {r:?}")
                };
                let name = String::from_utf8(name.clone()).expect("a name");
                let ended = r.contains_key(&9);
                let of = |v| read_id(v).expect("an id");
                (!ended).then(|| (of(&ev.fields[&2]), name, of(&r[&5]), *start))
            })
            .collect()
    }

    /// What the world does each tick, from `from` until `until`, a tick every 50 ms: what is due is fired, an activity
    /// whose moves have ended ends or goes on, and what is begun is aimed. The refusals of both.
    fn ticks(&mut self, from: Micros, until: Micros) -> Vec<(Id, Refusal)> {
        let mut refused = Vec::new();
        for at in (from..until).step_by(50_000) {
            let _ = self.run(at);
            refused.extend(self.acts.finish(
                &mut self.tree,
                &mut self.c,
                &mut self.moves,
                &mut self.due,
                &mut self.mint,
                at,
            ));
            if self.acts.goes_on() {
                refused.extend(self.begin(at));
            }
        }
        refused
    }
}

/// #10932: two who meet on open ground make several movements in order. Each begins for both at one moment, when the one
/// before it has ended for both, however unlike their lengths; a wave and a handshake are made at the other, a clap at
/// oneself; who has made its shorter list waits; and after the last the activity is over and both are free.
#[test]
fn i10932_movements_in_order_begin_together_and_the_activity_ends_after_the_last() {
    let one = ["souls:wave", "souls:clap", "souls:handshake"];
    let mut w = in_order(2, 0x75, &one, &["souls:wave", "souls:handshake"]);
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let pair = w.paired_up();
    let refused = w.begin(2_000);
    assert!(refused.is_empty(), "{refused:?}");
    let refused = w.ticks(50_000, LASTS);
    assert!(refused.is_empty(), "{refused:?}");
    let made = w.begun_moves();
    let named: Vec<_> = made.iter().map(|m| (m.0, m.1.as_str(), m.2)).collect();
    assert_eq!(
        named,
        [
            (b0, "souls:wave", b1),
            (b1, "souls:wave", b0),
            (b0, "souls:clap", b0),
            (b1, "souls:handshake", b0),
            (b0, "souls:handshake", b1),
        ]
    );
    let at: Vec<u64> = made.iter().map(|m| m.3).collect();
    assert!(at[0] == at[1] && at[2] == at[3], "together: {at:?}");
    let long = |mv: &Move| mv.phases.iter().map(|p| p.length).sum::<Micros>() as u64;
    let (first, second) = (at[2] - at[0], at[4] - at[2]);
    assert!((long(&wave())..long(&wave()) + 100_000).contains(&first));
    assert!((long(&clap())..long(&clap()) + 100_000).contains(&second));
    assert!(w.acts.members(pair).is_none(), "over after the last");
    assert!(w.free(b0) && w.free(b1), "both are free");
    println!("i10932: {named:?} at {at:?} µs");
}

/// #10932: a leave ends the list at once, also between two of its movements: nothing begins after it, and the one left
/// alone is out of it too.
#[test]
fn i10932_nobody_makes_another_movement_after_a_leave() {
    for between in [false, true] {
        let list = ["souls:wave", "souls:clap", "souls:wave"];
        let mut w = in_order(2, 0x76, &list, &list);
        let (b0, b1) = (w.bodies[0], w.bodies[1]);
        let pair = w.paired_up();
        assert!(w.begin(2_000).is_empty());
        let long: Micros = wave().phases.iter().map(|p| p.length).sum();
        let at = if between { 2_000 + long + 1 } else { 100_000 };
        let _ = w.run(at);
        if between {
            // The wave has ended for both; the leave comes before the next begins.
            assert!(w.moves.is_empty());
            let refused = w.acts.finish(
                &mut w.tree,
                &mut w.c,
                &mut w.moves,
                &mut w.due,
                &mut w.mint,
                at,
            );
            assert!(refused.is_empty() && w.acts.goes_on());
        }
        let ask = w.ask(1, at);
        w.acts
            .leave(
                &mut w.tree,
                &mut w.c,
                &mut w.moves,
                &mut w.due,
                &mut w.mint,
                ask,
                b1,
                pair,
            )
            .expect("a leave is always accepted");
        assert!(w.memberships(b0).is_empty() && w.memberships(b1).is_empty());
        let _ = w.ticks(at + 50_000, LASTS);
        let named: Vec<_> = w.begun_moves().into_iter().map(|m| (m.0, m.1)).collect();
        assert_eq!(
            named,
            [(b0, "souls:wave".to_owned()), (b1, "souls:wave".to_owned())],
            "between two: {between}"
        );
        assert!(w.free(b0) && w.free(b1), "both are free");
    }
}

/// #10932: two have joined a greeting that nobody has started yet, and one leaves: the other stays in it and waits, as
/// with a single movement.
#[test]
fn i10932_a_leave_before_the_start_leaves_the_other_waiting() {
    let list = ["souls:wave", "souls:clap"];
    let mut w = in_order(2, 0x78, &list, &list);
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let ask = w.ask(0, 1_000);
    let act = w
        .acts
        .propose(&mut w.tree, &mut w.mint, ask, &n(PAIR), w.root)
        .expect("proposed");
    for (who, role) in [(0, "test:first"), (1, "test:second")] {
        let (ask, body) = (w.ask(who, 1_000), w.bodies[who]);
        w.acts
            .join(
                &mut w.tree,
                &mut w.mint,
                &mut w.c,
                ask,
                body,
                act,
                &n(role),
                1,
            )
            .expect("joined");
    }
    assert!(!w.acts.started(act), "nobody has started it");
    w.leave(1, act, 2_000);
    assert!(w.memberships(b1).is_empty(), "who left is out");
    assert_eq!(w.memberships(b0).len(), 1, "the other waits");
    let left = w.acts.members(act).expect("it is there still");
    assert_eq!(left.iter().map(|m| m.body).collect::<Vec<_>>(), [b0]);
}

/// #10932: a list that ends in held hands lasts until somebody leaves; one interrupted by a restart is over, as a
/// single move is, and none of it is made again.
#[test]
fn i10932_a_list_may_end_in_held_hands_and_a_restart_ends_it() {
    let list = ["souls:wave", "souls:hold_hand"];
    let mut w = in_order(2, 0x77, &list, &list);
    let pair = w.paired_up();
    assert!(w.begin(2_000).is_empty());
    assert!(w.ticks(50_000, LASTS).is_empty());
    assert_eq!(w.begun_moves().len(), 4);
    assert!(w.acts.started(pair) && !w.moves.is_empty(), "held on");

    let header = w.acts.header.clone();
    let mut log = w.setup.clone();
    log.extend(w.acts.stream.iter().cloned());
    let mut tree = super::Tree::start(w.root, n(super::GROUND));
    tree.apply(&header, &super::part(&header, &log))
        .expect("the log replays");
    let mut c = super::controller(w.root, &w.bodies);
    let (rules, mut kind) = (w.acts.rules.clone(), super::pair());
    for r in &mut kind.roles {
        r.mv = Some(n("souls:wave"));
        r.then = vec![n("souls:clap"), n("souls:hold_hand")];
    }
    w.acts = Activities::restore(header, rules, vec![kind], &tree, &mut c).expect("restored");
    w.tree = tree;
    w.c = c;
    w.moves = super::Moves::new();
    w.due = super::DueList::new();
    let refused = w.ticks(LASTS, LASTS + 200_000);
    assert!(refused.is_empty(), "{refused:?}");
    assert!(w.begun_moves().is_empty(), "nothing is made again");
    assert!(w.acts.members(pair).is_none(), "it is over");
}

/// `k` bodies whose pair's roles each make `list` in a round of eight beats, one movement on each beat of `at`.
fn in_a_round(k: usize, seed: u8, list: &[&str], at: &[i64]) -> World {
    let mut w = in_order(k, seed, list, list);
    let mut kind = pair();
    kind.beat = true;
    for r in &mut kind.roles {
        let mut list = list.iter().map(|m| n(m));
        r.mv = list.next();
        r.then = list.collect();
        r.round = Some(replica::activity::Round {
            beats: 8,
            at: at.to_vec(),
        });
    }
    w.acts = Activities::new(
        header(w.root),
        rules(&w.souls),
        w.tree.to_state().next,
        vec![kind],
    );
    w
}

impl World {
    /// What the world does each tick of 50 ms from `from` until `until` for those in a round: what is due is fired, and
    /// the round's starts are given when one is due or a movement has ended. The refusals, and how often it looked.
    fn round(&mut self, from: Micros, until: Micros) -> (Vec<(Id, Refusal)>, usize) {
        let (mut refused, mut looks) = (Vec::new(), 0);
        for at in (from..until).step_by(50_000) {
            let before = self.moves.is_empty();
            let _ = self.run(at);
            if self.acts.start_due(at) || before != self.moves.is_empty() {
                looks += 1;
                refused.extend(self.begin(at));
            }
        }
        (refused, looks)
    }
}

/// #11547: both make the first movement on beat 0 of the round and the second on beat 4, by the world's own beat of half
/// a second, over and over and at one's own place, none left out; in a rest nothing is looked at, and after a leave
/// nothing starts any more.
#[test]
fn i11547_a_round_goes_by_the_worlds_beat() {
    let mut w = in_a_round(2, 0x7a, &["souls:nod", "souls:bow"], &[0, 4]);
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let pair = w.paired_up();
    assert!(w.begin(2_000).is_empty());
    assert!(w.begun_moves().is_empty(), "beat 4 is two seconds off");
    for at in (50_000..1_500_000).step_by(50_000) {
        assert!(!w.acts.start_due(at), "a rest: {at}");
    }
    assert!(w.free(b0) && w.free(b1), "in a rest both hands are its own");
    let (refused, first) = w.round(1_500_000, 5_400_000);
    assert!(refused.is_empty(), "{refused:?}");
    assert!(
        w.free(b0) && w.free(b1),
        "and again after a nod, until half a second before the next start"
    );
    let (refused, looks) = w.round(5_400_000, 41_000_000);
    assert!(refused.is_empty(), "{refused:?}");
    let looks = first + looks;
    let made = w.begun_moves();
    for (i, two) in made.chunks(2).enumerate() {
        let beat = 4 * (i as u64 + 1);
        let named = if beat.is_multiple_of(8) {
            "souls:nod"
        } else {
            "souls:bow"
        };
        let of: BTreeSet<Id> = two.iter().map(|m| m.0).collect();
        assert_eq!(of, BTreeSet::from([b0, b1]), "beat {beat}");
        for (body, name, at, start) in two {
            assert_eq!((name.as_str(), *start), (named, beat * 500_000));
            assert_eq!(at, body, "at one's own place");
        }
    }
    assert_eq!(made.len(), 2 * 20, "beats 4 to 80, none left out");
    assert!(looks <= 3 * 20, "{looks} looks at 20 starts");
    let ask = w.ask(0, 41_000_000);
    w.acts
        .leave(
            &mut w.tree,
            &mut w.c,
            &mut w.moves,
            &mut w.due,
            &mut w.mint,
            ask,
            b0,
            pair,
        )
        .expect("a leave is always accepted");
    let made = w.begun_moves();
    let _ = w.round(41_050_000, 50_000_000);
    let more = w.begun_moves().split_off(made.len());
    assert!(more.iter().all(|m| m.0 == b1), "who left makes none");
    assert_eq!(more.len(), 5, "who stays goes on: beats 84 to 100");
}

/// #11547: a start that is refused is left out, not put off; the next is tried again, and a row of refusals is told once.
#[test]
fn i11547_a_refused_start_is_left_out_and_told_once() {
    let mut w = in_a_round(2, 0x7b, &["souls:nowhere", "souls:bow"], &[0, 4]);
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    w.paired_up();
    assert!(w.begin(2_000).is_empty());
    let (refused, _) = w.round(50_000, 20_500_000);
    let of = |b: Id| refused.iter().filter(|(x, _)| *x == b).count();
    // Beats 8, 16, 24, 32 and 40 are refused; a bow that worked stands between any two of them.
    assert_eq!((of(b0), of(b1)), (5, 5), "{refused:?}");
    let bows = w.begun_moves();
    assert!(
        bows.iter()
            .all(|m| m.1 == "souls:bow" && m.3 / 500_000 % 8 == 4)
    );
    assert_eq!(bows.len(), 2 * 5, "beats 4, 12, 20, 28 and 36");

    let mut w = in_a_round(2, 0x7c, &["souls:nowhere"], &[0]);
    w.paired_up();
    assert!(w.begin(2_000).is_empty());
    let (refused, _) = w.round(50_000, 20_500_000);
    assert_eq!(
        refused.len(),
        2,
        "five starts refused in a row, told once to each"
    );
}

/// #11547: a movement exactly as long as the beats to its next start is made at every start, also where each tick comes a
/// little after the beat.
#[test]
fn i11547_a_movement_as_long_as_its_gap_misses_no_start() {
    for late in [0, 20_000, 49_000] {
        let mut w = in_a_round(2, 0x7d, &["souls:bow", "souls:bow"], &[0, 4]);
        w.paired_up();
        assert!(w.begin(2_000).is_empty());
        let (refused, _) = w.round(50_000 + late, 20_500_000);
        assert!(refused.is_empty(), "{refused:?}");
        let starts: Vec<u64> = w.begun_moves().iter().step_by(2).map(|m| m.3).collect();
        let every: Vec<u64> = (1..=10).map(|i| i * 2_000_000).collect();
        assert_eq!(starts, every, "{late} µs late");
    }
}

/// #11547: a choir answers its caller four beats later by its own count: neither moves the other's start, and when the
/// caller leaves the choir goes on, on the same beats as before.
#[test]
fn i11547_an_answer_goes_on_without_its_caller() {
    let mut w = in_a_round(2, 0x7e, &["souls:nod"], &[0]);
    let mut kind = pair();
    kind.beat = true;
    for (r, (mv, at)) in (kind.roles.iter_mut()).zip([("souls:nod", 0), ("souls:bow", 4)]) {
        r.mv = Some(n(mv));
        r.round = Some(replica::activity::Round {
            beats: 8,
            at: vec![at],
        });
    }
    w.acts = Activities::new(
        header(w.root),
        rules(&w.souls),
        w.tree.to_state().next,
        vec![kind],
    );
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    let act = w.paired_up();
    assert!(w.begin(2_000).is_empty());
    let beats = |w: &World, b: Id| -> Vec<u64> {
        let of = w.begun_moves().into_iter().filter(|m| m.0 == b);
        of.map(|m| m.3 / 500_000).collect()
    };
    let (refused, _) = w.round(50_000, 13_000_000);
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(beats(&w, b0), [8, 16, 24], "the caller");
    assert_eq!(beats(&w, b1), [4, 12, 20], "the choir");
    let ask = w.ask(0, 13_000_000);
    w.acts
        .leave(
            &mut w.tree,
            &mut w.c,
            &mut w.moves,
            &mut w.due,
            &mut w.mint,
            ask,
            b0,
            act,
        )
        .expect("a leave is always accepted");
    let left = beats(&w, b0).len();
    let _ = w.round(13_050_000, 23_000_000);
    assert_eq!(beats(&w, b0).len(), left, "who left makes none");
    assert_eq!(beats(&w, b1), [4, 12, 20, 28, 36, 44], "the choir goes on");
}

/// #11547: one who joins while the others are in a round comes in at the next start, on their beats, at the movement
/// that is due; nobody starts anew for it, and it is told nothing.
#[test]
fn i11547_a_third_comes_in_at_the_next_start() {
    let mut w = in_a_round(3, 0x7f, &["souls:nod", "souls:bow"], &[0, 4]);
    let mut kind = super::crew(3);
    kind.beat = true;
    for r in &mut kind.roles {
        r.mv = Some(n("souls:nod"));
        r.then = vec![n("souls:bow")];
        r.round = Some(replica::activity::Round {
            beats: 8,
            at: vec![0, 4],
        });
    }
    w.acts = Activities::new(
        header(w.root),
        rules(&w.souls),
        w.tree.to_state().next,
        vec![kind],
    );
    let (b0, b2) = (w.bodies[0], w.bodies[2]);
    let act = w.paired_up();
    assert!(w.begin(2_000).is_empty());
    let (refused, _) = w.round(50_000, 4_300_000);
    assert!(refused.is_empty(), "{refused:?}");
    let ask = w.ask(2, 4_300_000);
    let revision = w.acts.live[&act].node.revision;
    w.acts
        .join(
            &mut w.tree,
            &mut w.mint,
            &mut w.c,
            ask,
            b2,
            act,
            &n("test:side"),
            revision,
        )
        .expect("joined");
    assert!(w.begin(4_300_000).is_empty());
    let (refused, _) = w.round(4_350_000, 13_000_000);
    assert!(refused.is_empty(), "{refused:?}");
    let of = |b: Id| -> Vec<(String, u64)> {
        let of = w.begun_moves().into_iter().filter(|m| m.0 == b);
        of.map(|m| (m.1, m.3 / 500_000)).collect()
    };
    let (first, third) = (of(b0), of(b2));
    let beats: Vec<u64> = first.iter().map(|m| m.1).collect();
    assert_eq!(beats, [4, 8, 12, 16, 20, 24], "nobody starts anew");
    assert_eq!(third, first[2..], "in step from beat 12 on");
}

/// #11547: a movement cut short is not made again on the same beat; the next start is made as ever.
#[test]
fn i11547_one_cut_short_waits_for_the_next_start() {
    let mut w = in_a_round(2, 0x80, &["souls:nod", "souls:nod"], &[0, 4]);
    let b0 = w.bodies[0];
    let act = w.paired_up();
    assert!(w.begin(2_000).is_empty());
    let _ = w.round(50_000, 4_050_000);
    let made = w.begun_moves().len();
    assert_eq!(made, 4, "both on beats 4 and 8");
    let nod = w.acts.live[&act].moves[&b0];
    w.moves
        .cancel(&mut w.c, &mut w.due, nod, 4_030_000, n("claim-taken"))
        .expect("it was making it");
    assert!(w.begin(4_030_000).is_empty());
    let _ = w.round(4_050_000, 5_450_000);
    assert_eq!(w.begun_moves().len(), made, "not twice on beat 8");
    let (refused, _) = w.round(5_450_000, 6_200_000);
    assert!(refused.is_empty(), "{refused:?}");
    let more = w.begun_moves().split_off(made);
    assert_eq!(more.len(), 2, "both on beat 12: {more:?}");
}

/// #11547: one whose hands are full leaves its starts out, told once, while the other goes on; once they are free it
/// makes the next start, in step again.
#[test]
fn i11547_full_hands_leave_starts_out_and_free_ones_come_in_again() {
    let mut w = in_a_round(2, 0x81, &["souls:nod"], &[0]);
    let (b0, b1) = (w.bodies[0], w.bodies[1]);
    w.paired_up();
    assert!(w.begin(2_000).is_empty());
    let one_hand = replica::bodies::SkillShape {
        name: n("test:holds"),
        claims: vec![Want::One(Class::Manipulator)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let both = [0, 1].map(|_| w.c.claim(b0, &one_hand).expect("a free hand"));
    let (refused, _) = w.round(50_000, 13_000_000);
    let whose: Vec<Id> = refused.iter().map(|r| r.0).collect();
    assert_eq!(whose, [b0], "told once in three rounds: {refused:?}");
    for hand in both {
        w.c.release(b0, hand).expect("let go");
    }
    let (refused, _) = w.round(13_000_000, 21_000_000);
    assert!(refused.is_empty(), "{refused:?}");
    let beats = |b: Id| -> Vec<u64> {
        let of = w.begun_moves().into_iter().filter(|m| m.0 == b);
        of.map(|m| m.3 / 500_000).collect()
    };
    assert_eq!(beats(b0), [32, 40], "in step again");
    assert_eq!(beats(b1), [8, 16, 24, 32, 40], "the other went on");
}
