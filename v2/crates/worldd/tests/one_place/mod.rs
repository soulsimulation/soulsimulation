//! Two who drive two things to one place: both come there, both get out, and both drive off again.
//!
//! Each world is driven through several times, so that what two do with the place one trip leaves them in is asked too:
//! the second sets off six seconds after the first, whichever of them is first, at the same moment, and once the first
//! stands there. What is wrong with any trip is said for all of them at the end.

use super::*;

/// How far from the place asked for one may come to stand, mm.
const WITHIN: i64 = 6_000;
/// How long at most from the later answer that a thing stands to both on their feet, and from the first boarding to that.
const OUT: Duration = Duration::from_secs(20);
const ALL: Duration = Duration::from_secs(180);

/// When the second is steered.
#[derive(Clone, Copy, Debug)]
enum Then {
    After(u64),
    /// At the same moment.
    Together,
    /// Once the first stands there.
    Parked,
}

/// A steer to `to` or a place within [`WITHIN`] of it.
fn near([x, z]: [i64; 2]) -> BTreeMap<u64, Value> {
    let mut p = there([x, z]);
    p.insert(2, int(WITHIN * 1_000));
    p
}

/// `of` under another name, `by` mm beside where it stands.
fn beside_it(of: Thing, name: &'static str, by: i64) -> Thing {
    Thing {
        name,
        at: [of.at[0] + by, of.at[1]],
        ..of
    }
}

/// Both get into their own of the first two things of `place`, are steered to `to`, the one of number `first` first, and
/// get out there: what is wrong with that.
fn trip(
    place: &Place,
    who: &mut [(Client, Id)],
    to: [i64; 2],
    (first, then): (usize, Then),
) -> Vec<String> {
    let tag = format!("to {to:?} mm, {first} first, the other {then:?}");
    println!("{tag}");
    let ids = [0, 1].map(|k| place.im.nodes[place.driven[k].name]);
    let mut wrong = Vec::new();
    let began = Instant::now();
    for k in [0, 1] {
        let on = who[k].0.act("eden:ride", Some(ids[k]), BTreeMap::new());
        if let Err(why) = on {
            wrong.push(format!("{tag}: {k} does not get on: {why}"));
        }
    }
    let order = [first, 1 - first];
    let mut asks = |k: usize| who[k].0.send("carrier:steer", Some(ids[k]), near(to));
    asks(order[0]);
    match then {
        Then::After(s) => std::thread::sleep(Duration::from_secs(s)),
        Then::Together => {}
        Then::Parked => std::thread::sleep(Duration::from_secs(1)),
    }
    if let Then::Parked = then {
        place.stands_of(order[0], Duration::from_secs(120));
    }
    who[order[1]]
        .0
        .send("carrier:steer", Some(ids[order[1]]), near(to));
    for k in order {
        if let Err(why) = who[k].0.answer("carrier:steer") {
            wrong.push(format!("{tag}: {k} does not set off: {why}"));
        }
    }
    for k in order {
        place.stands_of(k, Duration::from_secs(120));
    }
    let there = Instant::now();
    let rides = [0, 1].map(|k| place.ride_of(k));
    for (k, ride) in rides.iter().enumerate() {
        let end = ride.now();
        let far = [0, 1].map(|i| (end.at[i] - to[i] * 1_000) as f64 / 1e6);
        println!(
            "{k} stands {:.2} m from there, {end:?}",
            far[0].hypot(far[1])
        );
        if ride.short() {
            wrong.push(format!("{tag}: {k} is put down short of it"));
            println!("{k} said {:?}", ride.said);
        }
        if !beside(end.at, to.map(|v| v * 1_000), WITHIN) {
            wrong.push(format!("{tag}: {k} stands too far off, {end:?}"));
        }
        let seat = place.on_foot(who[k].1).last().and_then(|r| r.seat);
        if seat != Some(ids[k]) {
            wrong.push(format!("{tag}: {k} is in {seat:?}"));
        }
    }
    let one = Swept::standing(&rides[0].make, rides[0].now());
    let corners = outline(&rides[1].make, rides[1].now());
    let near = corners
        .into_iter()
        .filter_map(|q| one.nearer(q, 1_000_000))
        .min();
    println!("they stand {near:?} um apart (none: more than a metre)");
    if near == Some(0) {
        wrong.push(format!("{tag}: one stands in the other"));
    }
    let asked = answers::now();
    for k in [0, 1] {
        let (hand, body) = &mut who[k];
        if let Err(why) = hand.act("eden:stand", Some(*body), BTreeMap::new()) {
            wrong.push(format!("{tag}: {k} does not get out: {why}"));
            continue;
        }
        let rows = place.on_foot(*body);
        let last = rows.last().expect("a row");
        let is = rides[k].now().at;
        if last.seat.is_some() || !beside([last.at.x, last.at.z], is, 4_000) {
            wrong.push(format!(
                "{tag}: {k} is not out beside its own: {:?}",
                last.at
            ));
        }
        if rides[k].time(last.tick) < asked {
            wrong.push(format!(
                "{tag}: {k} was seen before it was asked to get out"
            ));
        }
    }
    let (out, all) = (there.elapsed(), began.elapsed());
    println!("both out {out:?} after both stood, {all:?} in all");
    if out > OUT || all > ALL {
        wrong.push(format!("{tag}: {out:?} to get out, {all:?} in all"));
    }
    wrong
}

fn trips(name: &str, things: &[Thing], all: &[([i64; 2], (usize, Then))]) {
    let place = Place::with(name, things);
    let served = serve(&place.dir);
    let mut who: Vec<(Client, Id)> = (1..=2).map(|n| place.join(n)).collect();
    let mut wrong = Vec::new();
    for &(to, how) in all {
        wrong.extend(trip(&place, &mut who, to, how));
    }
    let rides = [0, 1].map(|k| place.ride_of(k));
    for ride in &rides {
        ride.check(&[]);
    }
    println!("nearest to each other {} um", nearest(&rides));
    println!("{name}: {} of {} trips' faults", wrong.len(), all.len());
    for w in &wrong {
        println!("WRONG {name} {w}");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    drop(served);
    place.end();
}

/// On open ground, and close before a wall 60 m long.
const OPEN: [i64; 2] = [40_000, -40_000];
const WALL: [i64; 2] = [35_000, -97_600];

#[test]
fn two_bicycles_come_to_one_place_and_leave_again() {
    // As near side by side as they stand in a rack.
    let things = [BICYCLE, beside_it(BICYCLE, "bicycle-2", 800)];
    let all = [
        (OPEN, (0, Then::After(6))),
        (WALL, (1, Then::After(6))),
        (OPEN, (0, Then::Together)),
        (WALL, (0, Then::Together)),
        (OPEN, (1, Then::Parked)),
    ];
    trips("bicycles-one-place", &things, &all);
}

/// The same of two cars, and at a place where a car stands that nobody drives.
#[test]
fn two_cars_come_to_one_place_and_leave_again() {
    let idle = Thing {
        name: "car-idle",
        at: [60_000, 0],
        yaw: 90_000,
        ..CAR
    };
    let things = [CAR, beside_it(CAR, "car-2", 3_000), idle];
    let all = [
        (OPEN, (0, Then::After(6))),
        (WALL, (1, Then::After(6))),
        (idle.at, (0, Then::Together)),
        (WALL, (0, Then::Together)),
        (OPEN, (1, Then::Parked)),
    ];
    trips("cars-one-place", &things, &all);
}

/// The place is a hut, as whoever names one means it: they stand by it.
fn by_the_huts(first: Thing, second: &'static str, by: i64) {
    let [north, long, far] = HUTS.map(|h| h.1);
    let all = [
        (north, (0, Then::After(6))),
        (long, (1, Then::After(6))),
        (far, (0, Then::Together)),
        (north, (1, Then::Parked)),
        (long, (0, Then::Together)),
        (far, (1, Then::After(3))),
    ];
    trips(second, &[first, beside_it(first, second, by)], &all);
}

#[test]
fn two_bicycles_come_to_one_hut_and_leave_again() {
    by_the_huts(HUT_BICYCLE, "hut-bicycle-2", 800);
}

#[test]
fn two_cars_come_to_one_hut_and_leave_again() {
    by_the_huts(HUT_CAR, "hut-car-2", 3_000);
}

/// The same at two places on roads: both stand in the lane there.
#[test]
fn two_cars_come_to_one_place_on_a_road_and_leave_again() {
    let things = [ROAD_CAR, beside_it(ROAD_CAR, "road-car-2", 3_000)];
    let all = [
        ([80_000, -60_000], (0, Then::After(6))),
        ([130_000, -140_000], (1, Then::After(6))),
        ([80_000, -60_000], (0, Then::Together)),
        ([130_000, -140_000], (0, Then::Together)),
    ];
    trips("cars-one-road", &things, &all);
}
