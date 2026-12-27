//! #11559: a place on a thing that has fallen over is not offered and not taken: the rule reads the thing's turn alone,
//! so it is the same for whatever has a place.

use super::*;
use crate::slots::PLACE_OVERTURNED;
use replica::effects::Refusal;

/// A turn of `deg` degrees about the x axis, or the z axis (`side`), then of `yaw` about the vertical.
fn turned(deg: i64, side: bool, yaw: i64) -> Quat {
    let about = |deg: i64| Quat::from_yaw_mdeg(deg * 1_000).expect("a yaw");
    let [w, _, by, _] = about(deg).parts();
    let lean = if side {
        Quat::new(w, 0, 0, by)
    } else {
        Quat::new(w, by, 0, 0)
    };
    about(yaw).then(lean.expect("a lean")).expect("a turn")
}

/// Whichever way it leans and faces: up to 45 degrees it is used, past that it has fallen, upside down too.
#[test]
fn i11559_a_thing_has_fallen_past_45_degrees_whichever_way() {
    let w = world(chair());
    let at = w.slots.place(w.chair).expect("the chair").clone();
    for side in [false, true] {
        for yaw in [0, 90, 135, -60] {
            for (deg, fallen) in [
                (0, false),
                (5, false),
                (12, false),
                (44, false),
                (46, true),
                (80, true),
                (90, true),
                (135, true),
                (179, true),
            ] {
                let facing = turned(deg, side, yaw);
                let at = PlaceAt {
                    facing,
                    ..at.clone()
                };
                assert_eq!(at.overturned(), fallen, "{deg} degrees, turned {yaw}");
            }
        }
    }
}

fn ask(w: &mut World, slot: Option<u64>) -> Result<u64, Refusal> {
    let (sit, geo) = (mv("souls:sit"), w.geo());
    let ask = Request {
        body: w.bodies[0],
        thing: w.chair,
        slot,
        mv: &sit,
        stance: Stance::Sit,
    };
    let done = w.slots.commit(
        &mut w.c,
        &mut w.due,
        &mut w.mint,
        &mut w.moves,
        &geo,
        &w.floors,
        &[ask],
        0,
    );
    done.into_iter().next().expect("an answer").1
}

/// Fallen, its place is in no offer and refused by name; leaning, or upright again, it is a seat; and who waits for it
/// is told both times.
#[test]
fn i11559_a_fallen_seat_is_not_offered_until_it_is_upright_again() {
    let mut w = world(chair());
    let (thing, body) = (w.chair, w.bodies[0]);
    let upright = w.slots.place(thing).expect("the chair").clone();
    let leaned = |deg| PlaceAt {
        facing: turned(deg, true, 0),
        ..upright.clone()
    };
    w.slots.changes();

    assert!(w.slots.follow(thing, vec![leaned(80)]));
    assert_eq!(w.slots.changes(), vec![thing], "it fell");
    assert_eq!(w.slots.free(&w.c, body, thing), None);
    assert!(w.slots.free_places(thing, 1).is_empty() && w.slots.full(thing, 1));
    for slot in [None, Some(1)] {
        let why = ask(&mut w, slot).expect_err("it lies on its side");
        assert_eq!(why.name, PLACE_OVERTURNED, "{}", why.detail);
        assert!(
            why.detail.contains("has fallen over")
                && why.detail.contains("next: ask for a place on"),
            "{}",
            why.detail
        );
    }
    assert_eq!(w.slots.holder(thing), None, "nobody took it");

    assert!(w.slots.follow(thing, vec![leaned(5)]));
    assert_eq!(w.slots.changes(), vec![thing], "it stands again");
    assert_eq!(w.slots.free(&w.c, body, thing), Some(1));
    ask(&mut w, None).expect("a chair that only leans is sat on");
}

/// A place on a course is offered as its course offers it, whatever its turn; a body in a place keeps it when its thing
/// is found fallen as the world is opened again.
#[test]
fn i11559_a_ride_and_one_already_seated_are_left_as_they_are() {
    let mut w = world(chair());
    let (thing, body) = (w.chair, w.bodies[0]);
    let fallen = PlaceAt {
        facing: turned(90, false, 0),
        ..w.slots.place(thing).expect("the chair").clone()
    };
    assert!(w.slots.follow(thing, vec![fallen]));
    w.slots
        .restore(
            &mut w.c,
            body,
            (thing, Some(1)),
            Some(Vec3::ZERO),
            None,
            Stance::Sit,
            0,
        )
        .expect("its own place");
    assert_eq!(w.slots.holder_in(thing, 1), Some(body));
    assert!(w.slots.ground_refused(body, thing, Some(1)).is_none());
    // Another hears why at once: to wait until the first leaves is no use.
    for slot in [None, Some(1)] {
        let why = w.slots.ground_refused(w.bodies[1], thing, slot);
        assert_eq!(why.expect("fallen").name, PLACE_OVERTURNED);
    }

    let mut w = world(chair());
    let at = w.slots.place(w.chair).expect("the chair").clone();
    let fallen = PlaceAt {
        facing: turned(90, false, 0),
        ..at.clone()
    };
    assert!(w.slots.follow(w.chair, vec![fallen]));
    assert!(w.slots.overturned(w.chair, 1));
    let course = crate::courses::Course {
        stations: vec![
            crate::courses::Station {
                at: at.point,
                dwell: 0,
            },
            crate::courses::Station {
                at: Vec3::new(3_000_000, at.point.y, at.point.z),
                dwell: 0,
            },
        ],
        shape: crate::courses::Shape::Once,
        speed: 1_000_000,
        t0: 0,
        within: 30_000_000,
        going: Default::default(),
    };
    w.slots.drives(w.chair, &course).expect("a course");
    assert!(!w.slots.overturned(w.chair, 1), "its course's to say");
}
