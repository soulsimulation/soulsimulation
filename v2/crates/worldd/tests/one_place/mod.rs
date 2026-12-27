//! Two who drive two things to one place: both come there, both get out, and both drive off again.
//!
//! Each world is driven through several times, so that what two do with the place one trip leaves them in is asked too:
//! the second sets off six seconds after the first, whichever of them is first, at the same moment, and once the first
//! stands there. What is wrong with any trip is said for all of them at the end.
//!
//! Most of these worlds run on the machine's clock. That of the two cars on open ground and before the wall runs on the
//! test's ([`Asked`], #11214): there the second car's search is long, and on a slow machine it came back after the ten
//! seconds an act has.

use super::*;

/// The world's tick, µs (`answers::Config`'s default).
const TICK_US: i64 = 50_000;

/// The clock of a world served with `WORLDD_TEST_CLOCK=1` (#6999): its ticks run only when the test asks, and each waits
/// until every way searched for is back, however long that takes the machine. So the world never runs past a search, and
/// what the test waits for it counts in the world's ticks.
struct Asked {
    s: UnixStream,
    /// The tick the world stands at.
    tick: i64,
}

impl Asked {
    fn connect(dir: &Path) -> Asked {
        let s = UnixStream::connect(dir.join("gateway.clock")).expect("the test clock's socket");
        // Only so that a run that never comes back fails by name.
        s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
        let mut c = Asked { s, tick: 0 };
        c.to(i64::MIN);
        c
    }

    /// Runs the world to tick `tick`, none when it stands there or past it (`serve::test_clock_listen` gives the bytes).
    fn to(&mut self, tick: i64) {
        fn take<const N: usize>(s: &mut UnixStream) -> [u8; N] {
            let mut b = [0; N];
            s.read_exact(&mut b).expect("the test clock's answer");
            b
        }
        let mut ask = tick.to_be_bytes().to_vec();
        // How many intents it waits for first: none, each lands on the tick it comes before.
        ask.extend(0u64.to_be_bytes());
        self.s.write_all(&ask).expect("the test clock asked");
        self.tick = i64::from_be_bytes(take(&mut self.s));
        let _: ([u8; 32], [u8; 8]) = (take(&mut self.s), take(&mut self.s));
        // The answers sent since: whoever asked reads them on their own socket.
        for _ in 0..u32::from_be_bytes(take(&mut self.s)) {
            let mut frame = vec![0; u32::from_be_bytes(take(&mut self.s)) as usize];
            self.s.read_exact(&mut frame).expect("an answer");
        }
    }

    /// One tick on, no sooner than a tick's time after the last.
    fn on(&mut self) {
        let from = Instant::now();
        self.to(self.tick + 1);
        std::thread::sleep(Duration::from_micros(TICK_US as u64).saturating_sub(from.elapsed()));
    }
}

/// How a world's time passes for the test: by itself, with the machine's, or only while the test waits.
enum Time {
    Machine(Instant),
    Asked(Asked),
}

impl Time {
    /// What `wait` comes to, which waits for the world.
    fn while_<T: Send>(&mut self, wait: impl FnOnce() -> T + Send) -> T {
        let Time::Asked(clock) = self else {
            return wait();
        };
        std::thread::scope(|s| {
            let waits = s.spawn(wait);
            while !waits.is_finished() {
                clock.on();
            }
            waits
                .join()
                .unwrap_or_else(|p| std::panic::resume_unwind(p))
        })
    }

    fn pass(&mut self, long: Duration) {
        match self {
            Time::Machine(_) => std::thread::sleep(long),
            Time::Asked(clock) => {
                for _ in 0..long.as_micros() as i64 / TICK_US {
                    clock.on();
                }
            }
        }
    }

    /// Waits until thing `k` of `place` stands on no course, at most two minutes.
    fn stands(&mut self, place: &Place, k: usize) {
        let (from, most) = (self.now(), Duration::from_secs(120));
        while !place.ride_of(k).stands() {
            assert!(
                self.now() - from < most,
                "{k} still on its way after {most:?}"
            );
            self.pass(Duration::from_millis(500));
        }
    }

    /// How long the world has run.
    fn now(&self) -> Duration {
        match self {
            Time::Machine(from) => from.elapsed(),
            Time::Asked(clock) => Duration::from_micros((clock.tick * TICK_US) as u64),
        }
    }

    /// The same as the time `ride` is told in.
    fn of(&self, ride: &Ride) -> Micros {
        match self {
            Time::Machine(_) => answers::now(),
            Time::Asked(clock) => ride.time(clock.tick as u64),
        }
    }
}

/// How many turns of the way thread a search may take. The longest seen of these two cars took 42, on a fast machine or
/// a slow one; a search that comes to nothing is given up after 750.
const TURNS_MOST: u32 = 100;

/// [`serve`] on the test's clock, and the turns each search for a way took, all of them once the world is gone.
fn serve_asked(dir: &Path) -> (Served, Time, std::thread::JoinHandle<Vec<u32>>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .env("WORLDD_TEST_CLOCK", "1")
        .env("WORLDD_TEST_WAY_TURNS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn_world()
        .unwrap();
    let err = BufReader::new(child.stderr.take().unwrap());
    let turns = std::thread::spawn(move || {
        let mut all = Vec::new();
        for l in err.lines().map_while(Result::ok) {
            let n = l.strip_prefix("worldd: a way was searched in ");
            all.extend(n.map(|n| n.trim_end_matches(" turns").parse::<u32>().unwrap()));
            eprintln!("{l}");
        }
        all
    });
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    print!("serve: {line}");
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    (served, Time::Asked(Asked::connect(dir)), turns)
}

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
    time: &mut Time,
    who: &mut [(Client, Id)],
    to: [i64; 2],
    (first, then): (usize, Then),
) -> Vec<String> {
    let tag = format!("to {to:?} mm, {first} first, the other {then:?}");
    println!("{tag}");
    let ids = [0, 1].map(|k| place.im.nodes[place.driven[k].name]);
    let mut wrong = Vec::new();
    let began = time.now();
    for k in [0, 1] {
        let hand = &mut who[k].0;
        let on = time.while_(|| hand.act("eden:ride", Some(ids[k]), BTreeMap::new()));
        if let Err(why) = on {
            wrong.push(format!("{tag}: {k} does not get on: {why}"));
        }
    }
    let order = [first, 1 - first];
    let mut asks = |k: usize| who[k].0.send("carrier:steer", Some(ids[k]), near(to));
    asks(order[0]);
    match then {
        Then::After(s) => time.pass(Duration::from_secs(s)),
        Then::Together => {}
        Then::Parked => {
            time.pass(Duration::from_secs(1));
            time.stands(place, order[0]);
        }
    }
    who[order[1]]
        .0
        .send("carrier:steer", Some(ids[order[1]]), near(to));
    for k in order {
        let hand = &mut who[k].0;
        if let Err(why) = time.while_(|| hand.answer("carrier:steer")) {
            wrong.push(format!("{tag}: {k} does not set off: {why}"));
        }
    }
    for k in order {
        time.stands(place, k);
    }
    let there = time.now();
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
    let asked = [0, 1].map(|k| time.of(&rides[k]));
    for k in [0, 1] {
        let (hand, body) = &mut who[k];
        let off = time.while_(|| hand.act("eden:stand", Some(*body), BTreeMap::new()));
        if let Err(why) = off {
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
        if rides[k].time(last.tick) < asked[k] {
            wrong.push(format!(
                "{tag}: {k} was seen before it was asked to get out"
            ));
        }
    }
    let (out, all) = (time.now() - there, time.now() - began);
    println!("both out {out:?} after both stood, {all:?} in all");
    if out > OUT || all > ALL {
        wrong.push(format!("{tag}: {out:?} to get out, {all:?} in all"));
    }
    wrong
}

fn trips(name: &str, things: &[Thing], all: &[([i64; 2], (usize, Then))]) {
    let place = Place::with(name, things);
    let served = serve(&place.dir);
    trips_in(name, place, (served, Time::Machine(Instant::now())), all);
}

fn trips_in(
    name: &str,
    place: Place,
    (served, mut time): (Served, Time),
    all: &[([i64; 2], (usize, Then))],
) {
    let mut who = Vec::new();
    for n in 1..=2 {
        who.push(time.while_(|| place.join(n)));
    }
    let mut wrong = Vec::new();
    for &(to, how) in all {
        wrong.extend(trip(&place, &mut time, &mut who, to, how));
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

/// The same of two cars, and at a place where a car stands that nobody drives; on the test's clock ([`Asked`]). That
/// clock waits for every search, so what a search costs is asked for itself.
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
    let place = Place::with("cars-one-place", &things);
    let (served, time, turns) = serve_asked(&place.dir);
    trips_in("cars-one-place", place, (served, time), &all);
    let turns = turns.join().unwrap();
    println!("the searches took {turns:?} turns");
    // Each steer has one, so none told is a test that measures nothing.
    assert!(
        turns.len() >= 2 * all.len(),
        "{} searches told",
        turns.len()
    );
    let most = turns.iter().max();
    assert!(most <= Some(&TURNS_MOST), "a search took {most:?} turns");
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
