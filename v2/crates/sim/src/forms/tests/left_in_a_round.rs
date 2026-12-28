//! A Soul that leaves work its hands do again and again (a move with `for_s`) is free in the same tick, in any phase of
//! the round, with nothing of the act done and nothing held; one whose legs are in the move is left at its next phase.

use super::*;
use replica::bodies::{Class, Want};
use skills::form_runner::Step;

/// Work at the thing's button for 28 s, in rounds of half a second to the contact, four on the point and half back, then
/// a short wait, so that what the act does is done at the end of the work.
fn at_work(legs: bool) -> (Bench, Id, Id) {
    let text = include_str!("../../../../skills/src/form_runner/kinds/lamp.json");
    let entry = parse(text).expect("JSON");
    let mut b = Bench::new();
    let mut work = b
        .library
        .iter()
        .find(|m| m.name.as_str() == "souls:press")
        .expect("press")
        .clone();
    work.name = Name::new("test:work").expect("a name");
    let mut there = work.phases[0].clone();
    there.name = Name::new("souls:slide").expect("a name");
    work.phases.insert(1, there);
    for (p, us) in work.phases.iter_mut().zip([500_000, 4_000_000, 500_000]) {
        p.length = us;
    }
    if legs {
        work.claims = vec![Want::All(Class::Locomotion)];
        work.blocks = vec![Class::Locomotion];
    }
    b.library.push(work);
    let (body, node) = b.add(&entry, Vec3::new(0, 0, 350_000), Vec3::ZERO);
    let steps = vec![
        Step::Move {
            name: Name::new("test:work").expect("a name"),
            at: Some(Name::new("souls:button").expect("a name")),
            on: None,
            repeat: Some(28_000_000),
        },
        Step::Wait(400_000),
    ];
    let effects = vec![skills::form_runner::Effect::Set {
        field: 1,
        to: Value::Uint(1),
    }];
    let asked = b.with_effects(
        body,
        node,
        steps,
        effects,
        intent(body, 0),
        Limits::default(),
    );
    assert!(matches!(asked, Ok(Asked::Started(_))), "{asked:?}");
    b.until_moving(body, 0);
    (b, body, node)
}

/// The run's end after its Soul leaves `after` µs into the work: how long it took, and how it ended.
fn left(legs: bool, after: Micros) -> (Micros, String) {
    let (mut b, body, node) = at_work(legs);
    let mut log = Vec::new();
    let until = b.now + after;
    while b.now < until {
        b.tick();
        b.flush(&mut log);
    }
    assert!(b.forms.in_repeat(body), "still at work");
    let now = b.now;
    let (mut w, forms) = b.world();
    forms.leave(&mut w, body, None, now).expect("left");
    b.flush(&mut log);
    while b.forms.ended.is_empty() && b.now < 60_000_000 {
        b.tick();
        b.flush(&mut log);
    }
    let [e] = b.forms.ended.as_slice() else {
        panic!("{:?}", b.forms.ended)
    };
    let end = (e.at - now, e.how.as_str().to_owned());
    assert!(
        effect_entries(&log).is_empty(),
        "nothing of the act is done"
    );
    assert_eq!(b.forms.holder(node), None, "the thing is free");
    assert!(
        super::super::reservations(&log).is_empty(),
        "in the log too"
    );
    b.clean();
    end
}

/// Red without the rule: the hands go on up to four seconds after the leave.
#[test]
fn a_soul_leaves_work_of_its_hands_in_the_middle_of_a_round_at_once() {
    // on the way to the point, on it, on the way back, and in a later round
    for after in [100_000, 2_000_000, 4_700_000, 12_000_000] {
        assert_eq!(left(false, after), (0, "left".to_owned()), "{after}");
    }
    let (waits, how) = left(true, 2_000_000);
    println!("a move of the legs is left after {waits} us");
    assert!(waits > 1_000_000 && how == "left", "{waits} {how}");
}

/// Work that is not left is done as before: whole rounds until its time has passed, then what the act does.
#[test]
fn work_that_is_not_left_ends_with_its_last_round_and_does_what_it_is_for() {
    let (mut b, body, _) = at_work(false);
    let (from, mut log) = (b.now, Vec::new());
    while !b.forms.is_empty() && b.now < 60_000_000 {
        b.tick();
        b.flush(&mut log);
    }
    let [e] = b.forms.ended.as_slice() else {
        panic!("{:?}", b.forms.ended)
    };
    println!("six rounds of 5 s in {} us", e.at - from);
    assert_eq!((e.body, e.how.as_str()), (body, "done"));
    assert!((29_000_000..=32_000_000).contains(&(e.at - from)));
    assert_eq!(effect_entries(&log).len(), 1, "once");
}
