//! #8136: an activity some have agreed to, one of them still in another, begins by itself once the last of them is free:
//! however that one came free (it left with a move still running or with none, walked away, or the other activity ended),
//! whatever the other was, and over a restart in between. It does not begin with one who took its yes back or is gone,
//! waits for who is too far away, and its members hear why from the first tick on. What was said last counts: an order given
//! after the yes goes first, one older than the yes gives way. Of several that can begin the earliest yes goes first.
//! `cargo test -p worldd --test together agreed -- --nocapture`.
use super::crossed::members;
use super::in_a_crowd::{Crowd, SECOND};
use super::*;

/// The longest from a leave to the beginning, µs: a move may run on for the kinds' `leave_within`, then a few ticks.
const SOON: Micros = 400_000 + 4 * 50_000;

impl Crowd {
    /// Soul `n` offers `kind` to `asked`: the activity.
    fn offers(&mut self, n: u64, kind: &str, asked: &[u64]) -> Id {
        let asked = asked.iter().map(|n| soul(*n).to_value()).collect();
        let fields = [
            (1, Value::Text(name(&full(kind)))),
            (2, Value::Text(name(&offerer(kind)))),
            (3, Value::Array(asked)),
        ];
        self.send(n, "activity:offer", ground(), &fields);
        self.pass(2);
        let made = self.run.entries().into_iter().rev().find_map(|e| {
            let Body::Changes(cs) = e.body else {
                return None;
            };
            cs.iter().find_map(|c| match &c.change {
                Change::Create { node, kind: k, .. } if k.as_str() == full(kind) => Some(*node),
                _ => None,
            })
        });
        made.expect("offered")
    }

    fn says_yes(&mut self, n: u64, activity: Id) {
        self.send(n, "activity:accept", activity, &[]);
        self.pass(2);
    }

    fn leaves(&mut self, n: u64, activity: Id) {
        self.send(n, "activity:leave", activity, &[]);
        self.pass(2);
    }

    /// When the log says `what` of `activity`, in order.
    fn said(&self, what: &str, activity: Id) -> Vec<Micros> {
        (self.run.entries().into_iter())
            .filter(|e| e.envelope.node == activity)
            .filter(|e| {
                (e.events.iter().flatten())
                    .any(|v| v.name.as_str() == format!("souls:activity-{what}"))
            })
            .map(|e| e.envelope.at)
            .collect()
    }

    /// The events `what` that name `activity` first.
    fn events(&self, what: &str, activity: Id) -> Vec<BTreeMap<u64, Value>> {
        let all = self.run.entries().into_iter();
        all.flat_map(|e| e.events.into_iter().flatten())
            .filter(|v| v.name.as_str() == what)
            .map(|v| v.fields)
            .filter(|f| read_id(&f[&1]).ok() == Some(activity))
            .collect()
    }

    /// Why its members were told that `activity` waits, in order.
    fn waits(&self, activity: Id) -> Vec<String> {
        let told = self.events("souls:member-waiting", activity).into_iter();
        told.map(|f| match &f[&2] {
            Value::Bytes(b) => String::from_utf8(b.clone()).unwrap(),
            Value::Text(t) => t.as_str().to_owned(),
            v => panic!("a reason: {v:?}"),
        })
        .collect()
    }

    /// Whom the last word on why `activity` waits names.
    fn waits_for(&self, activity: Id) -> Vec<Id> {
        let told = self.events("souls:member-waiting", activity);
        match told.last().and_then(|f| f.get(&11)) {
            Some(Value::Array(who)) => who.iter().map(|b| read_id(b).unwrap()).collect(),
            _ => Vec::new(),
        }
    }

    /// Soul `n` does `what` of its own, for long, and is at it.
    fn orders(&mut self, n: u64, what: &str) {
        let (target, hour) = (soul(n), self.tick * 50_000 + 3_000_000_000);
        match what {
            "souls:follow" => self.send_until(n, what, soul(4), &[], hour),
            _ => self.send(n, what, target, &[]),
        }
        self.pass(3 * SECOND);
    }

    fn begun(&self, activity: Id) -> bool {
        !self.said("started", activity).is_empty()
    }

    /// Souls 1 and 2 in `other`, for a second; then Soul 4 asks `asked` for `kind`, who all say yes, Soul 1 among them.
    fn agreed(other: &str, kind: &str, asked: &[u64]) -> (Crowd, Id, Id) {
        let mut c = Crowd::of(12);
        let first = c.offers(1, other, &[2]);
        c.says_yes(2, first);
        c.pass(SECOND);
        assert!(c.begun(first), "{other}: the first one runs");
        let then = c.offers(4, kind, asked);
        for n in asked {
            c.says_yes(*n, then);
        }
        (c, first, then)
    }

    /// `then` began once, within [`SOON`] of the last who left `first`.
    fn began_after(&self, first: Id, then: Id, row: &str) {
        let (left, began) = (self.said("left", first), self.said("started", then));
        println!("i8136: {row}: left at {left:?}, began at {began:?}");
        let last = *left.last().expect("somebody left");
        assert_eq!(began.len(), 1, "{row}: it begins by itself, once");
        assert!(
            (last..=last + SOON).contains(&began[0]),
            "{row}: {} µs after the last was free",
            began[0] - last
        );
    }
}

/// Whatever the other activity is, a dance, an exercise, a hold, a follow, a standing group or a talk, with a move
/// running as Soul 1 leaves it or with none.
#[test]
fn i8136_it_begins_once_the_last_has_left_something_else() {
    let rows = [
        (DANCE, GROUP),
        (RING, ROWS),
        (C_JUMPS, GROUP),
        (C_DANCE, C_JUMPS),
        (HOLD, GROUP),
        (FOLLOW, DANCE),
        (GROUP, RING),
        (TALK, TALK),
    ];
    for (other, kind) in rows {
        let (mut c, first, then) = Crowd::agreed(other, kind, &[1]);
        c.pass(2 * SECOND);
        assert!(!c.begun(then), "{other}: Soul 1 is still in it");
        c.leaves(1, first);
        c.pass(SECOND);
        c.began_after(first, then, &format!("{kind} after {other}"));
        assert!(c.said("left", then).is_empty(), "nobody left the new one");
        c.run.stop();
    }
}

/// Soul 1 leaves the dance by walking away from it: it gets where it goes, and then the other begins.
#[test]
fn i8136_it_begins_after_a_walk_away() {
    let (mut c, first, then) = Crowd::agreed(DANCE, GROUP, &[1]);
    assert!(!c.begun(then));
    c.walk(1, (at(1).x + 5_000_000, at(1).z));
    c.pass(2 * SECOND);
    assert!(!c.said("left", first).is_empty(), "it left the dance");
    assert!(!c.begun(then), "it still walks");
    c.pass(6 * SECOND);
    assert!(c.run.last(1).0.x > at(1).x + 4_500_000, "it got there");
    assert_eq!(c.said("started", then).len(), 1, "and then it begins");
    let told = ["body-in-activity", "together.not-free"];
    assert_eq!(c.waits(then), told, "told once for each reason");
    c.run.stop();
}

/// What Soul 1 orders as it leaves, or just before or after, goes before what it agreed to earlier: its walk of 40 m and
/// its seat are reached. What needs it near waits on and lapses, both told why and that.
#[test]
fn i8136_an_order_goes_before_an_older_yes() {
    for kind in [C_DANCE, PAIRS, GROUP] {
        for how in ["walk", "leave, walk", "leave, later walk", "walk, sit"] {
            let (mut c, first, then) = Crowd::agreed(DANCE, kind, &[1]);
            let far = (at(1).x + 40_000_000, at(1).z);
            if how.starts_with("leave") {
                c.send(1, "activity:leave", first, &[]);
            }
            if how == "leave, later walk" {
                c.pass(4);
            }
            c.walk(1, far);
            if how.ends_with("sit") {
                c.pass(5);
                c.send(1, "eden:sit", chair(), &[]);
            }
            c.pass(5 * SECOND);
            assert!(!c.begun(then), "{kind}, {how}: it is on its way");
            c.pass(35 * SECOND);
            let p = c.run.last_pose(1).expect("it moved");
            match how.ends_with("sit") {
                true => assert!(p.frame.slot.is_some(), "{kind}, {how}: it sits"),
                false => assert!((p.position.x - far.0).abs() < 1_000_000, "{kind}, {how}"),
            }
            if kind == GROUP {
                // A group stands wherever its members are: it begins when Soul 1 is idle.
                assert!(c.begun(then), "{kind}, {how}: then it begins");
            } else {
                // The chair is near enough for the wider dance: who sits there has to get up first.
                let next = match how.ends_with("sit") && kind == C_DANCE {
                    true => "together.not-standing",
                    false => "together.too-far",
                };
                let told = ["body-in-activity", "together.not-free", next];
                assert_eq!(c.waits(then), told, "{kind}, {how}");
                c.pass(160 * SECOND);
                assert!(!c.begun(then), "{kind}, {how}: never from there");
                assert_eq!(c.events("souls:offer-lapsed", then).len(), 1, "both told");
            }
            c.run.stop();
        }
    }
}

/// Who asked has gone 40 m away as the last comes free: nothing begins, both hear why, once; it begins when they stand
/// together again.
#[test]
fn i8136_it_waits_for_one_too_far_away() {
    for kind in [C_DANCE, PAIRS] {
        let (mut c, first, then) = Crowd::agreed(DANCE, kind, &[1]);
        c.walk(4, (at(1).x + 20_000_000, at(1).z));
        c.pass(20 * SECOND);
        c.leaves(1, first);
        c.pass(5 * SECOND);
        assert!(!c.begun(then), "{kind}: 20 m apart");
        let told = ["body-in-activity", "together.too-far"];
        assert_eq!(c.waits(then), told, "{kind}");
        assert_eq!(c.waits_for(then), [soul(1)], "{kind}: far from who asked");
        c.walk(4, (at(1).x + 1_500_000, at(1).z + 500_000));
        c.pass(20 * SECOND);
        assert_eq!(c.said("started", then).len(), 1, "{kind}: near again");
        c.run.stop();
    }
}

/// Soul 4 is busy in `busy` as `asked` agree to its `kind`, Soul 1 at `own` since before its yes, for long; then Soul 4 is
/// free, after a restart or none: whether it has begun 2 s later.
fn begins_with(own: &str, busy: &str, kind: &str, asked: &[u64], restart: bool) -> bool {
    let row = format!("{own}, {kind}, {asked:?}, {restart}");
    let mut c = Crowd::of(12);
    let first = c.offers(4, busy, &[5]);
    c.says_yes(5, first);
    c.orders(1, own);
    let then = c.offers(4, kind, asked);
    for n in asked {
        c.says_yes(*n, then);
    }
    assert_eq!(members(&c.run, then).len(), asked.len() + 1, "{row}");
    assert!(!c.begun(then), "{row}: who asked is busy");
    if restart {
        c = c.started_again();
    }
    c.leaves(4, first);
    c.pass(2 * SECOND);
    let begun = c.begun(then);
    println!("i8136: {row}: begun {begun}, told {:?}", c.waits(then));
    c.run.stop();
    begun
}

/// What Soul 1 was at before its yes, for long, gives way to what it agreed to, as it does where all are free at the yes:
/// a follow, a dance alone, a sit on the ground. So with two and with three.
#[test]
fn i8136_an_order_older_than_the_yes_gives_way() {
    for own in ["souls:follow", "eden:dance", "eden:sit_down"] {
        assert!(begins_with(own, GROUP, GROUP, &[1], false), "{own}");
        assert!(begins_with(own, GROUP, GROUP, &[1, 3], false), "{own}");
        assert!(begins_with(own, TALK, TALK, &[1], false), "{own}");
    }
}

/// So where who asked leaves with a move still running, and for a follow over a restart.
#[test]
fn i8136_an_older_order_gives_way_after_a_last_move_and_a_restart() {
    for own in ["souls:follow", "eden:dance", "eden:sit_down"] {
        for asked in [&[1][..], &[1, 3]] {
            assert!(begins_with(own, DANCE, C_DANCE, asked, false), "{own}");
        }
    }
    for asked in [&[1][..], &[1, 3]] {
        assert!(begins_with("souls:follow", GROUP, GROUP, asked, true));
    }
}

/// Its members hear why it waits from the first tick on, and for whom: one another activity holds, two, and then the one
/// who is left.
#[test]
fn i8136_its_members_hear_at_once_for_whom_it_waits() {
    let (mut c, first, then) = Crowd::agreed(DANCE, GROUP, &[1]);
    assert_eq!(c.waits(then), ["body-in-activity"]);
    assert_eq!(c.waits_for(then), [soul(1)]);
    c.leaves(1, first);
    c.pass(SECOND);
    assert_eq!(c.waits(then).len(), 1, "nothing more, it began");
    c.run.stop();

    let mut c = Crowd::of(12);
    let first = c.offers(1, DANCE, &[2, 3]);
    c.says_yes(2, first);
    c.says_yes(3, first);
    let then = c.offers(4, GROUP, &[1, 2]);
    c.says_yes(1, then);
    c.says_yes(2, then);
    assert_eq!(c.waits_for(then), [soul(1), soul(2)]);
    c.leaves(1, first);
    c.pass(SECOND);
    assert_eq!(c.waits_for(then), [soul(2)]);
    c.run.stop();
}

/// The same orders, given after the yes, go first: nothing begins while they last.
#[test]
fn i8136_an_order_newer_than_the_yes_goes_first() {
    for own in ["souls:follow", "eden:dance", "eden:sit_down"] {
        for asked in [&[1][..], &[1, 3]] {
            let mut c = Crowd::of(12);
            let first = c.offers(4, GROUP, &[5]);
            c.says_yes(5, first);
            let then = c.offers(4, GROUP, asked);
            for n in asked {
                c.says_yes(*n, then);
            }
            c.orders(1, own);
            c.leaves(4, first);
            c.pass(10 * SECOND);
            assert!(!c.begun(then), "{own}, {asked:?}");
            assert_eq!(c.waits(then), ["body-in-activity", "together.not-free"]);
            assert_eq!(c.waits_for(then), [soul(1)], "{own}, {asked:?}");
            c.run.stop();
        }
    }
}

/// Soul 4's first agreement waits for Soul 1, 30 m off; its second, with Soul 3 beside it, begins at once all the same. The
/// first waits on, and begins once Soul 1 is back and Soul 4 has left the second.
#[test]
fn i8136_one_that_cannot_begin_keeps_no_other_waiting() {
    for asked in [&[3][..], &[3, 6]] {
        let (mut c, _, x) = Crowd::agreed(DANCE, C_DANCE, &[1]);
        c.walk(1, (at(1).x + 30_000_000, at(1).z));
        c.pass(24 * SECOND);
        assert_eq!(*c.waits(x).last().unwrap(), "together.too-far");
        let y = c.offers(4, GROUP, asked);
        for n in asked {
            c.says_yes(*n, y);
        }
        c.pass(2);
        assert!(c.begun(y) && !c.begun(x), "the second begins");
        assert_eq!(members(&c.run, y).len(), asked.len() + 1);
        c.walk(1, (at(1).x, at(1).z));
        c.pass(24 * SECOND);
        assert!(!c.begun(x), "Soul 4 is in the second");
        assert_eq!(*c.waits(x).last().unwrap(), "body-in-activity");
        assert_eq!(c.waits_for(x), [soul(4)]);
        c.leaves(4, y);
        c.pass(SECOND);
        assert!(c.begun(x), "and then the first");
        c.run.stop();
    }
}

/// Two agreements wait for Soul 1: the one it said yes to first begins, whoever asked; also after a restart. Once it has
/// left that one, the other begins.
#[test]
fn i8136_the_earliest_yes_goes_first() {
    for (one, two) in [(4, 5), (5, 4)] {
        for restart in [false, true] {
            let (mut c, first, x) = {
                let mut c = Crowd::of(12);
                let first = c.offers(1, DANCE, &[2]);
                c.says_yes(2, first);
                c.pass(SECOND);
                let x = c.offers(one, GROUP, &[1]);
                c.says_yes(1, x);
                (c, first, x)
            };
            let y = c.offers(two, GROUP, &[1]);
            c.says_yes(1, y);
            if restart {
                c = c.started_again();
            }
            c.leaves(1, first);
            c.pass(SECOND);
            assert!(c.begun(x) && !c.begun(y), "{one} first, {restart}");
            c.leaves(1, x);
            c.pass(SECOND);
            assert!(c.begun(y), "{one} first, {restart}: then the other");
            c.run.stop();
        }
    }
}

/// The other one ends by itself, for both: a greeting whose moves are over.
#[test]
fn i8136_it_begins_when_the_other_is_over_for_all() {
    let mut c = Crowd::of(12);
    let first = c.offers(1, HUG, &[2]);
    c.says_yes(2, first);
    let then = c.offers(4, GROUP, &[1]);
    c.says_yes(1, then);
    assert!(c.begun(first) && !c.begun(then), "the hug still runs");
    c.pass(10 * SECOND);
    c.began_after(first, then, "the other ended");
    c.run.stop();
}

/// Three agree and two of them are busy, in a dance of three: nothing begins until the second of the two is free.
#[test]
fn i8136_it_waits_for_each_who_is_busy() {
    let mut c = Crowd::of(12);
    let first = c.offers(1, DANCE, &[2, 3]);
    c.says_yes(2, first);
    c.says_yes(3, first);
    c.pass(SECOND);
    let then = c.offers(4, GROUP, &[1, 2]);
    c.says_yes(1, then);
    c.says_yes(2, then);
    c.leaves(1, first);
    c.pass(2 * SECOND);
    assert!(!c.begun(then), "Soul 2 still dances");
    c.leaves(2, first);
    c.pass(SECOND);
    c.began_after(first, then, "two busy");
    assert_eq!(members(&c.run, then), [soul(4), soul(1), soul(2)]);
    c.run.stop();
}

/// A dance of two is over for both when one leaves (#12053): what both agreed to begins with both.
#[test]
fn i8136_it_begins_with_both_whom_one_leave_frees() {
    let (mut c, first, then) = Crowd::agreed(DANCE, GROUP, &[1, 2]);
    assert!(!c.begun(then));
    c.leaves(1, first);
    c.pass(SECOND);
    c.began_after(first, then, "one leave frees two");
    assert_eq!(members(&c.run, then), [soul(4), soul(1), soul(2)]);
    c.run.stop();
}

/// Who took its yes back is not waited for and is not in it: two alone begin nothing, and of three the others begin.
#[test]
fn i8136_a_yes_taken_back_begins_nothing_with_that_one() {
    let (mut c, first, then) = Crowd::agreed(DANCE, GROUP, &[1]);
    c.leaves(1, then);
    c.leaves(1, first);
    c.pass(5 * SECOND);
    assert!(!c.begun(then), "nobody is left to do it with");
    c.run.stop();

    let (mut c, _, then) = Crowd::agreed(DANCE, GROUP, &[1, 3]);
    assert!(!c.begun(then), "Soul 1 still dances");
    c.leaves(1, then);
    c.pass(SECOND);
    assert_eq!(c.said("started", then).len(), 1, "the other two begin");
    assert_eq!(members(&c.run, then), [soul(4), soul(3)]);
    c.run.stop();
}

/// Who is away too long is taken out of both: the other one's end begins nothing with it.
#[test]
fn i8136_nothing_begins_with_one_who_is_gone() {
    for other in [GROUP, DANCE] {
        let (mut c, first, then) = Crowd::agreed(other, RING, &[1]);
        let here = |n| (soul(n), n != 1);
        let words = (1..=12).map(here).collect();
        let word = answers::Event::Presence(1, words, true);
        c.run.world.events.send(word).unwrap();
        c.pass(125 * SECOND);
        assert!(!gones(&c.run).is_empty(), "{other}: Soul 1 was taken out");
        assert!(!c.said("left", first).is_empty());
        assert!(!c.begun(then), "{other}: nothing began with it");
        c.run.stop();
    }
}

/// The world stops between the leaving and the beginning, as the last move still runs, and while Soul 1 still dances.
#[test]
fn i8136_it_begins_over_a_restart() {
    let (mut c, first, then) = Crowd::agreed(DANCE, GROUP, &[1]);
    c.send(1, "activity:leave", first, &[]);
    while c.said("left", first).is_empty() {
        c.pass(1);
    }
    assert!(!c.begun(then), "its move still runs");
    let mut c = c.started_again();
    c.pass(SECOND);
    assert_eq!(c.said("started", then).len(), 1, "begun after the restart");
    c.run.stop();

    let (c, first, then) = Crowd::agreed(DANCE, GROUP, &[1]);
    let mut c = c.started_again();
    c.pass(2 * SECOND);
    assert!(!c.begun(then), "Soul 1 dances on");
    c.leaves(1, first);
    c.pass(SECOND);
    c.began_after(first, then, "left after a restart");
    c.run.stop();
}

/// What was proposed and joined, and not offered, is begun by a member's word alone, also after a restart.
#[test]
fn i8136_a_proposal_waits_for_its_word_over_a_restart() {
    let mut c = Crowd::of(12);
    c.send(
        1,
        "activity:propose",
        ground(),
        &[(1, Value::Text(name(&full(GROUP))))],
    );
    c.pass(2);
    let group = c.run.entries().into_iter().find_map(|e| match e.body {
        Body::Changes(cs) => cs.iter().find_map(|c| match &c.change {
            Change::Create { node, .. } => Some(*node),
            _ => None,
        }),
        _ => None,
    });
    let group = group.expect("proposed");
    for n in [1, 2] {
        c.send(n, "activity:join", group, &[]);
        c.pass(2);
    }
    assert_eq!(members(&c.run, group).len(), 2);
    let mut c = c.started_again();
    c.pass(2 * SECOND);
    assert!(!c.begun(group));
    c.run.stop();
}
