//! #3603 A2: a seat on a thing that moves on a course (a rowing punt) is boarded only while the thing stands at its
//! home with a crossing's time of its stop left. Asked before a form walks a body to it ([`Slots::boardable`]), so a
//! body is never walked toward a punt that has left its stop or stands out on the water.

use replica::ids::{Id, Scope};
use replica::pose::Vec3;
use sim::courses::punts::{BOARDING, moorings, once, once_through};
use sim::ground::Water;
use sim::links::boarding::CROSSING;
use sim::slots::Slots;

#[test]
fn a_punt_is_boardable_only_at_its_stop() {
    let m = 1_000_000;
    let pond = Water {
        place: Id::new(Scope([0x36; 16]), 1).unwrap(),
        ring: vec![[0, 0], [40 * m, 0], [40 * m, 12 * m], [0, 12 * m]],
        line: Vec::new(),
        width: 0,
        level: m,
    };
    let own = moorings(&[pond], None, |_| true).remove(0).course;
    let home = own.stations[0].at;
    let punt = Id::new(Scope([0x36; 16]), 2).unwrap();
    let chair = Id::new(Scope([0x36; 16]), 3).unwrap();
    let mut slots = Slots::new();
    slots.moving(punt, &own, home).unwrap();
    let away = |r: Result<(), replica::effects::Told>| r.map_err(|e| e.refusal.name);

    // Its own loop: boardable in its stop while a crossing's time is left, not after, not out on the loop.
    assert_eq!(away(slots.boardable(punt, 0)), Ok(()));
    assert_eq!(away(slots.boardable(punt, BOARDING - CROSSING)), Ok(()));
    assert_eq!(
        away(slots.boardable(punt, BOARDING - CROSSING + 1)),
        Err("boarding-frame-away")
    );
    assert_eq!(
        away(slots.boardable(punt, BOARDING + 20 * m)),
        Err("boarding-frame-away")
    );
    // Steered out over the water and standing there for good: never boardable.
    let out = Vec3::new(home.x + 10 * m, home.y, home.z);
    let steered = once(home, &[out], 100 * m).unwrap();
    slots.moving(punt, &steered, home).unwrap();
    assert_eq!(
        away(slots.boardable(punt, 200 * m)),
        Err("boarding-frame-away"),
        "standing offshore"
    );
    // #9480: nobody can say when it is back, so no number is said and no wait is its next step.
    let r = slots.boardable(punt, 200 * m).unwrap_err();
    assert_eq!(r.next, None);
    let bare = format!("{} is not at its stop", replica::world_model::show(punt));
    assert_eq!(r.refusal.detail, bare);
    // Rowed back to its home and standing there: boardable again.
    let back = once(out, &[home], 200 * m).unwrap();
    slots.moving(punt, &back, home).unwrap();
    assert_eq!(
        away(slots.boardable(punt, 210 * m)),
        Err("boarding-frame-away"),
        "on its way"
    );
    // #9480: its course brings it home: the wait until then is the next step, and true.
    let r = slots.boardable(punt, 210 * m).unwrap_err();
    let Some(replica::intents::NextStep::Wait { s }) = r.next.as_deref() else {
        panic!("a wait: {r:?}")
    };
    let then = |s: i64| slots.boardable(punt, 210 * m + s * 1_000_000).is_ok();
    let s = i64::try_from(*s).unwrap();
    assert_eq!((then(s), then(s - 1)), (true, false), "{r}");
    assert_eq!(away(slots.boardable(punt, 300 * m)), Ok(()), "home");
    // #11169: held where it was steered, whoever would rise is told what takes it home now; on its way there, only when.
    let held = once_through(home, &[(out, 120 * m), (home, 0)], 400 * m, m).unwrap();
    slots.moving(punt, &held, home).unwrap();
    for (at, told) in [(405, true), (420, true), (535, false)] {
        let r = slots.leavable(punt, at * m).unwrap_err();
        assert_eq!(r.name, "boarding-frame-away");
        assert!(r.detail.contains("back at its stop in"), "{}", r.detail);
        let next = r.detail.contains("next: send carrier:land");
        assert_eq!(next, told, "{}", r.detail);
    }
    assert!(slots.leavable(punt, 600 * m).is_ok());
    // A thing on no course is not asked.
    assert_eq!(away(slots.boardable(chair, 0)), Ok(()));
}
