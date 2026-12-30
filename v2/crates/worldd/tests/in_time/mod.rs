//! A steer to where its thing cannot get is answered while whoever steers still waits, with the nearest place it can come
//! to (#11434).

use super::*;

/// The car of a world with [`YARD`].
pub const YARD_CAR: Thing = Thing {
    name: "yard-car",
    ..CAR
};

/// Where [`YARD`] is, and the posts in it and about it, a metre and a half apart: all the ground there but for a lane 9 m
/// wide to each gate and across the yard. So the ground is as much cut up as a garden's, and to ask it takes as long.
const TO: [i64; 2] = [55_000, -40_000];
pub fn posts() -> impl Iterator<Item = [i64; 2]> {
    let row = || {
        (-11..=11)
            .map(|k| k * 1_500)
            .filter(|v: &i64| v.abs() >= 4_500)
    };
    let walled = |v: i64| (v.abs() - 9_000).abs() < 700;
    let all = row().flat_map(move |x| row().map(move |z| [x, z]));
    let all = all.filter(move |[x, z]| !walled(*x) && !walled(*z));
    all.map(|[x, z]| [TO[0] + x, TO[1] + z])
}

/// How long the steer may take, and how long its answer is on its way at most.
const TIME: Duration = Duration::from_secs(3);
const ON_ITS_WAY: Duration = Duration::from_secs(1);

/// A car is steered into a yard whose gates it fits through with no room for its riders to step off, by an act that has
/// three seconds. It is refused within them, whether all three gates are tried by then or not, with the nearest place it can
/// come to and how far that still is from there; a steer to that place is taken, and the car comes to stand at it.
#[test]
fn a_drive_that_cannot_get_there_names_the_nearest_place_in_its_time() {
    let place = Place::with("in-time", &[YARD_CAR]);
    let served = serve(&place.dir);
    let (mut a, me) = place.join(1);
    a.form("ride", place.thing);
    let to = TO;
    let from = Instant::now();
    let by = answers::now() + TIME.as_micros() as i64;
    a.send_by(by, "carrier:steer", Some(place.thing), there(to));
    let why = a.answer("carrier:steer").expect_err("no way into the yard");
    let took = from.elapsed();
    println!("answered after {took:?}");
    assert!(took < TIME + ON_ITS_WAY, "answered after {took:?}");
    assert!(why.starts_with("no-way-in-time"), "{why}");
    let near = named(&why);
    assert!(
        why.contains("the nearest place a way was found to, still "),
        "{why}"
    );
    let off = |p: [i64; 2]| {
        let [x, z] = [0, 1].map(|k| (p[k] - to[k]) as f64);
        x.hypot(z)
    };
    let nearer = 5_000.0..off(START);
    assert!(
        nearer.contains(&off(near)),
        "neither there nor nearer: {why}"
    );
    a.done("carrier:steer", place.thing, there(near));
    let ride = place.stands(Duration::from_secs(90));
    ride.check(&[]);
    assert!(
        beside(ride.now().at, near.map(|v| v * 1_000), 300),
        "{:?} for {near:?}",
        ride.now()
    );
    a.form("stand", me);
    drop(served);
    place.end();
}
