//! #11552, served: boats under way keep off each other. One is steered round those that lie in its way; one goes round a boat
//! that is put down in its way while it is out, and comes to where it was steered; two whose ways cross, and two that meet head on, both come to where they were
//! steered and home again; a boat on its round goes round a boat that lies in it, before its berth too, and takes its round
//! up again. Where a boat has no room to go by, it stands before what lies there, through a restart too, as long as it would
//! hold where it was steered to, and then goes home the way it came; one on its way home stands there, however often it is
//! asked to land. Two that meet in a canal on their way home both come there, and two that set off in it, however long it is; where
//! neither has a place to let the other by, both are told so. Five times a second
//! nobody's hull is in another's.

use super::*;
use replica::kinds::defined;
use replica::schedule::course::{Shape, Station};
use sim::courses::punts::{Hull, takes_up};

/// A boat of the creator's own, 1.4 m by 3.4 m: whoever is at the oars rows it.
const SKIFF: &str = r#"{"format":"souls-entry/1","kind":"yard:NAME","owner":"thing",
  "points":{"bank":{"role":"stand","at_mm":[0,0,2200],"yaw_mdeg":180000},"grips":{"role":"contact","at_mm":[0,600,-100]}},
  "slots":{"oars":{"admits":"body","posture":"sit","most":1,"at_mm":[0,390,100],"yaw_mdeg":180000,"stand":"bank","board_mm":4000}},
  "geometry":{"bounds_mm":[1500,700,3400],"solids_mm":[[0,0,700,LONG,0,0,500]]},
  "forms":{"ride":{"who":"anyone","starts":"act","needs":[{"need":"slot_free","slot":"oars"}],
      "steps":[{"step":"walk_to","point":"oars"},{"step":"sit","slot":"oars"}],
      "effects":[{"change":"reparent","what":"actor","into":"oars","event":"took_the_oars"}]},
    "steer":{"who":"holder","starts":"act","needs":[],"steps":[{"step":"move","move":"steer","at":"grips"}],"effects":[]}},
  "vehicle":{"drive":"oars","steer":"steer","speed_mm_s":1500,"ground":"deep_water"}}"#;

/// Another berth on the first water, on the same bank as [`MOORED`].
const BESIDE: [i64; 2] = [11_000, -112_000];

fn skiff(name: &str, half: i64) -> String {
    let long = SKIFF.replace("3400", &(2 * half).to_string());
    long.replace("NAME", name)
        .replace("LONG", &half.to_string())
}

/// What a boat takes up of the water, its corners in mm.
type Corners = [[f64; 2]; 4];

/// How far a line along a side of either keeps two of them apart at least, mm: less than nothing where they overlap.
fn between(a: &Corners, b: &Corners) -> f64 {
    let sides = |c: &Corners| [0, 1].map(|k| [c[k + 1][0] - c[k][0], c[k + 1][1] - c[k][1]]);
    let axes = sides(a).into_iter().chain(sides(b));
    axes.map(|[x, z]| [x, z].map(|v| v / x.hypot(z)))
        .map(|[x, z]| {
            let span = |c: &Corners| {
                let on = c.map(|p| p[0] * x + p[1] * z);
                on.into_iter()
                    .fold((f64::MAX, f64::MIN), |(l, m), v| (l.min(v), m.max(v)))
            };
            let ((l0, m0), (l1, m1)) = (span(a), span(b));
            l0.max(l1) - m0.min(m1)
        })
        .fold(f64::MIN, f64::max)
}

impl Shore {
    /// The water each of `boats` takes up now, turned the way it came: its hull, and all of it, its oars out.
    fn hulls(&self, boats: &[Id]) -> Vec<(Id, [Corners; 2])> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let now = world_tick(&self.w) * TICK_US;
        let one = |&id: &Id| {
            let n = t.node(t.handle(id).unwrap()).unwrap();
            let course = n.fields().get(&F_COURSE).and_then(Course::read);
            let table = course.expect("on a course").load().unwrap();
            let (at, _) = table.at(now).expect("a place");
            let phase = table.phase(now).unwrap().0 % table.period;
            let came = (table.legs.iter().rev())
                .find(|l| l.stop.is_none() && l.start <= phase && l.from != l.to)
                .map(|l| [l.to.x - l.from.x, l.to.z - l.from.z]);
            let placed = n.place().unwrap().orientation;
            let ahead = placed.rotate(v3(0, 0, 1_000_000)).unwrap();
            let [x, z] = came.unwrap_or([ahead.x, ahead.z]);
            let entry = defined::entry_named(t, n.kind().as_str());
            let hull = worldd::hulls::size(t, entry.as_ref(), id);
            let hull = hull.unwrap_or(Hull::ROUND);
            let took = [hull, hull.out()].map(|hull| {
                let took = takes_up(at, [at.x + x, at.z + z], 0, hull).unwrap();
                took.ring.map(|p| p.map(|v| v as f64 / 1_000.0))
            });
            (id, took)
        };
        boats.iter().map(one).collect()
    }

    /// Runs the world until `done`, 5 min at most; no hull of `boats` is in another's by a centimetre at any fifth of a
    /// second of it. How far apart they were at least with their oars out, mm.
    fn apart_until(&self, boats: &[Id], what: &str, done: impl Fn() -> bool) -> f64 {
        let from = world_tick(&self.w);
        let mut least = f64::MAX;
        while !done() {
            let all = self.hulls(boats);
            for (n, (a, x)) in all.iter().enumerate() {
                for (b, y) in &all[n + 1..] {
                    let apart = between(&x[0], &y[0]);
                    assert!(apart > -10.0, "{what}: {a:?} in {b:?}: {x:?} {y:?}");
                    least = least.min(between(&x[1], &y[1]));
                }
            }
            let waited = world_since(&self.w, from);
            assert!(waited < Duration::from_secs(300), "{what}: {all:?}");
            pass(&self.w, Duration::from_millis(200));
        }
        let took = world_since(&self.w, from).as_secs();
        println!("{what}: {least:.0} mm apart at least, their oars out, after {took} s");
        least
    }

    fn near(&self, boat: Id, to: [i64; 2]) -> bool {
        let [x, _, z] = self.at(boat);
        (x - to[0]).abs().max((z - to[1]).abs()) < 1_000
    }

    /// Whether `boat` has come to `to` and stands there.
    fn there(&self, boat: Id, to: [i64; 2]) -> bool {
        let table = self.course(boat).unwrap().load().unwrap();
        let now = world_tick(&self.w) * TICK_US;
        self.near(boat, to) && table.stopped(now).unwrap().is_some()
    }

    /// Whether `boat` waits on its way, or brakes to.
    fn waits(&self, boat: Id) -> bool {
        let clock = self.course(boat).unwrap().going.clock;
        clock.is_some_and(|c| c.to == 0)
    }

    /// What whoever sits in `boat` was told of its waits (#11671): for each what it waits for, whether it says when it goes
    /// home, and what it does as it waits no more.
    fn told(&self, boat: Id) -> Vec<(Option<Id>, bool, Option<u64>)> {
        let of = |ev: &replica::effects::Event| {
            let does = ev.fields.get(&6).map(|v| match v {
                Value::Uint(n) => *n,
                _ => panic!("a number: {ev:?}"),
            });
            let on = ev
                .fields
                .get(&2)
                .map(|v| replica::effects::read_id(v).unwrap());
            (on, ev.fields.contains_key(&5), does)
        };
        let parts = logged(&self.w);
        let effects = parts.iter().flat_map(|p| p.effects.iter());
        effects
            .filter(|e| e.envelope.node == boat)
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == worldd::hulls::gives_way::WAITING)
            .map(of)
            .collect()
    }

    /// Whether whoever sits in `boat` was told that neither it nor the one it waits for can let the other by.
    fn neither(&self, boat: Id) -> bool {
        let parts = logged(&self.w);
        let mut effects = parts.iter().flat_map(|p| p.effects.iter());
        effects.any(|e| {
            let mut events = e.events.iter().flatten();
            e.envelope.node == boat
                && events.any(|ev| {
                    ev.name.as_str() == worldd::hulls::gives_way::WAITING
                        && ev.fields.contains_key(&7)
                })
        })
    }

    fn boards(&self, soul: &mut Hand, boat: Id) {
        let got = soul.act("eden:ride", boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "into it: {got:?}");
    }

    /// Steers `boat`, and it is taken.
    fn steers(&self, soul: &mut Hand, boat: Id, to: [i64; 2]) {
        let got = steer(soul, boat, to);
        assert_eq!(got.kind, 1, "off it goes: {got:?}");
        let end = self.course(boat).unwrap();
        let ends = |s: &replica::schedule::course::Station| {
            (s.at.x / 1_000 - to[0])
                .abs()
                .max((s.at.z / 1_000 - to[1]).abs())
                < 1_000
        };
        assert!(end.stations.iter().any(ends), "all the way there: {end:?}");
    }

    fn lands(&self, soul: &mut Hand, boat: Id) {
        let got = soul.act("carrier:land", boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "back: {got:?}");
    }

    /// The things that go round and round on the water.
    fn on_rounds(&self) -> Vec<Id> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let on = t.children(t.handle(self.w.ground).unwrap()).unwrap();
        let round = |n: &replica::tree::NodeRef<'_>| {
            let c = n.fields().get(&F_COURSE).and_then(Course::read);
            c.is_some_and(|c| c.shape == Shape::Loop)
        };
        let all = on.iter().filter_map(|&h| t.node(h));
        all.filter(round).map(|n| n.id()).collect()
    }

    /// Those of them on the first water.
    fn punts(&self) -> Vec<Id> {
        let mut all = self.on_rounds();
        all.retain(|id| (POND[0]..POND[1]).contains(&self.at(*id)[0]));
        all
    }
}

#[test]
fn a_boat_goes_round_one_that_is_put_in_its_way() {
    let y = seeded("way-round");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.makes(1, &skiff("skiff", 1_700), MOORED);
    let mut all = y.punts();
    all.push(boat);
    y.boards(&mut ada, boat);
    let to = [42_000, -100_000];
    y.steers(&mut ada, boat, to);
    // Put down 19 m ahead of it, right across its way.
    let other = y.makes(50, &skiff("dory", 1_700), OUT);
    all.push(other);
    y.apart_until(&all, "out", || y.there(boat, to));
    y.lands(&mut ada, boat);
    y.apart_until(&all, "home", || y.there(boat, MOORED));
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, boat);
    assert_eq!(y.at(other)[0], OUT[0], "the other lies where it lay");
}

/// Two that lie one behind the other on its way when it is steered: it goes round both, and home the same way, from where it
/// was to come to and from between them alike.
#[test]
fn a_boat_is_steered_round_what_lies_in_its_way() {
    let y = seeded("way-moored");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    // Off the round of the punt that is moored in the middle of that bank.
    let (moored, to) = ([11_000, -117_000], [42_000, -117_000]);
    let boat = y.makes(1, &skiff("skiff", 1_700), moored);
    let mut all = y.punts();
    all.push(boat);
    for (seq, name, at) in [
        (50, "dory", [21_000, -117_300]),
        (80, "wherry", [30_000, -116_500]),
    ] {
        all.push(y.makes(seq, &skiff(name, 1_700), at));
    }
    y.boards(&mut ada, boat);
    y.steers(&mut ada, boat, to);
    let steered = y.course(boat).unwrap();
    y.apart_until(&all, "out", || y.there(boat, to));
    // Nothing lay in its way that was not seen as it set off: it is on the course it was given.
    assert_eq!(y.course(boat).unwrap(), steered);
    y.lands(&mut ada, boat);
    y.apart_until(&all, "home", || y.there(boat, moored));
    // Between the two it is sent home.
    y.steers(&mut ada, boat, to);
    y.apart_until(&all, "out again", || y.at(boat)[0] > 25_500);
    y.lands(&mut ada, boat);
    let most = std::cell::Cell::new(0);
    y.apart_until(&all, "home from there", || {
        most.set(most.get().max(y.at(boat)[0]));
        y.there(boat, moored)
    });
    assert!(most.get() < 27_500, "it goes no farther: {}", most.get());
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, boat);
}

#[test]
fn boats_that_meet_under_way_both_come_there() {
    let y = seeded("way-both");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let mut ben = Hand::new(&y.socket, &y.w, y.w.souls[1]);
    // With oars that reach half a metre out to either side.
    let rowed = |name: &str| skiff(name, 1_700).replace("[1500,", "[2400,");
    let a = y.makes(1, &rowed("skiff"), MOORED);
    let b = y.makes(50, &rowed("dory"), BESIDE);
    let mut all = y.punts();
    all.extend([a, b]);
    y.boards(&mut ada, a);
    y.boards(&mut ben, b);
    // On one line toward each other; then their ways cross halfway of both; then they go by each other 1.8 m apart, so that
    // their hulls would be clear, but not their oars; then each goes home the way it came.
    y.steers(&mut ada, a, [42_000, -112_000]);
    y.apart_until(&all, "out", || y.there(a, [42_000, -112_000]));
    for (what, to_a, to_b) in [
        ("head on", [20_000, -112_000], [36_000, -112_000]),
        ("across", [42_000, -92_000], [14_000, -92_000]),
        ("side by side", [14_000, -95_600], [42_000, -92_000]),
    ] {
        y.steers(&mut ada, a, to_a);
        y.steers(&mut ben, b, to_b);
        let there = || y.there(a, to_a) && y.there(b, to_b);
        let least = y.apart_until(&[a, b], what, there);
        assert!(least > 0.0, "{what}, their oars out: {least} mm");
    }
    y.lands(&mut ada, a);
    y.lands(&mut ben, b);
    let home = || y.there(a, MOORED) && y.there(b, BESIDE);
    y.apart_until(&all, "home", home);
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, a);
    y.gets_off(&mut ben, b);
}

/// A boat on a round of its own with another put down at `lies`, on the leg that ends at the round's `next`: it goes round
/// that one and on to the end of the leg, takes its round up again at home, and sets off on it again.
fn on_its_round(tag: &str, lies: [i64; 2], next: usize) {
    let y = seeded(tag);
    let server = y.serve();
    let round = [[-55, -118], [-38, -118], [-38, -88], [-55, -88]].map(|p| p.map(|v| v * 1_000));
    let boat = y.makes(1, &skiff("skiff", 1_700), round[0]);
    let berth = y.course(boat).unwrap();
    drop(server);
    // It goes round and round, and stands at its berth for ten seconds each time.
    let own = Course {
        stations: (round.iter().enumerate())
            .map(|(n, [x, z])| Station {
                at: v3(x * 1_000, berth.stations[0].at.y, z * 1_000),
                dwell: if n == 0 { 10_000_000 } else { 0 },
            })
            .collect(),
        shape: Shape::Loop,
        t0: world_tick(&y.w) * TICK_US,
        within: 120_000_000,
        ..berth
    };
    plant(&y.w, &[boat], F_COURSE, own.to_value());
    let _server = y.serve();
    let other = y.makes(50, &skiff("dory", 1_700), lies);
    let mut all = y.on_rounds();
    all.retain(|id| *id != boat && y.at(*id)[0] < 0);
    all.extend([boat, other]);
    let shape = || y.course(boat).unwrap().shape;
    y.apart_until(&all, "off its round", || shape() == Shape::Once);
    let way = y.course(boat).unwrap().stations;
    let on = way.iter().any(|s| s.at == own.stations[next].at);
    assert!(on, "by it, and on to the end of that leg: {way:?}");
    y.apart_until(&all, "on its way", || !y.near(boat, round[0]));
    y.apart_until(&all, "on it again", || shape() == Shape::Loop);
    let on = y.course(boat).unwrap();
    assert_eq!(on.stations, own.stations, "the round it left");
    let steer = y.field(boat, F_STEER);
    let steer = steer.as_ref().and_then(sim::courses::punts::Steer::read);
    assert_eq!(steer, None, "nobody steers it");
    assert_eq!(on.going.clock, None, "and nothing holds it");
    y.apart_until(&all, "off again", || !y.near(boat, round[0]));
}

#[test]
fn a_boat_on_its_round_goes_round_what_lies_in_it() {
    // In the middle of its second leg.
    on_its_round("way-round-again", [-38_000, -103_000], 2);
}

/// Before it sets off, 5 m ahead of its berth: it leaves on another way when it would have.
#[test]
fn a_boat_sets_off_on_its_round_by_what_lies_before_its_berth() {
    on_its_round("way-berth", [-50_000, -118_000], 1);
}

#[test]
fn a_boat_with_no_room_to_go_by_waits_and_goes_home() {
    let y = seeded("way-shut");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.makes(1, &skiff("skiff", 1_700), MOORED);
    y.boards(&mut ada, boat);
    y.steers(&mut ada, boat, [42_000, -100_000]);
    // From bank to bank, but for less than a boat is wide.
    let middle = [27_000, (POND[2] + POND[3]) / 2];
    let boom = y.makes(50, &skiff("boom", 22_000), middle);
    let all = [boat, boom];
    y.apart_until(&all, "up to it", || y.waits(boat));
    pass(&y.w, Duration::from_secs(4));
    let stands = y.at(boat);
    assert!(stands[0] < middle[0] - 2_400, "before it: {stands:?}");
    drop((ada, server));
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 1_000;
    // The clock goes on from what was written last: that it brakes.
    pass(&y.w, Duration::from_secs(3));
    assert_eq!(y.at(boat), stands, "it stands there after the restart");
    y.apart_until(&all, "home", || y.there(boat, MOORED));
    // She was told what it waited for and when it goes home, once and once more after the restart; then that it does.
    let waits = (Some(boom), true, None);
    assert_eq!(y.told(boat), [waits, waits, (None, false, Some(3))]);
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, boat);
}

#[test]
fn a_boat_whose_way_home_is_shut_waits_there_however_often_it_lands() {
    let y = seeded("way-land");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.makes(1, &skiff("skiff", 1_700), MOORED);
    y.boards(&mut ada, boat);
    let to = [42_000, -100_000];
    y.steers(&mut ada, boat, to);
    y.until(boat, to, true);
    let middle = [27_000, (POND[2] + POND[3]) / 2];
    let boom = y.makes(50, &skiff("boom", 22_000), middle);
    let all = [boat, boom];
    y.lands(&mut ada, boat);
    y.apart_until(&all, "up to it", || y.waits(boat));
    pass(&y.w, Duration::from_secs(4));
    let stands = y.at(boat);
    assert!(stands[0] > middle[0] + 2_400, "before it: {stands:?}");
    for _ in 0..5 {
        y.lands(&mut ada, boat);
        pass(&y.w, Duration::from_millis(700));
    }
    assert_eq!(y.at(boat), stands, "it gained nothing by asking");
    // Stopping and landing in turn it comes up to it, and no nearer from there.
    let mut in_turn = |times: usize| {
        for _ in 0..times {
            let got = ada.act("carrier:stop", boat, BTreeMap::new());
            assert_eq!(got.kind, 1, "it holds: {got:?}");
            y.lands(&mut ada, boat);
            pass(&y.w, Duration::from_millis(700));
        }
        y.at(boat)
    };
    let stands = in_turn(12);
    assert!(stands[0] > middle[0] + 5_000, "well before it: {stands:?}");
    assert_eq!(in_turn(5), stands, "nor by that");
    let node = Ref::Node(boom);
    y.edit(90, Op::Remove { node });
    y.apart_until(&[boat], "home", || y.there(boat, MOORED));
    // On its way home it does not say when: it waits until its way is free, and then that it goes on.
    let told = y.told(boat);
    let last = [(Some(boom), false, None), (None, false, Some(1))];
    assert!(told.ends_with(&last), "{told:?}");
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, boat);
}

/// A canal 16 m long in the first water.
const SHORT: Canal = Canal {
    water: POND,
    homes: [[11_000, -102_500], [45_000, -102_500]],
    middle: [28_000, -102_500],
    raft: [8_000, 10_250],
    boat: 1_700,
};

/// One 90 m long: from its middle more than 40 m to either end.
const LONG: Canal = Canal {
    water: [-66_000, 66_000, -125_000, -103_000],
    homes: [[-63_000, -114_000], [63_000, -114_000]],
    middle: [0, -114_000],
    raft: [45_000, 4_500],
    boat: 1_700,
};

#[test]
fn two_that_meet_in_a_canal_on_their_way_home_both_come_there() {
    let west = [[40_000, -102_500], [40_000, -115_000]];
    let east = [[16_000, -102_500], [16_000, -90_000]];
    meet_in_a_canal("way-canal", &SHORT, [&west, &east], false);
}

/// Neither has anywhere to go back to: both set off for home in the canal itself, so one lets the other by beside its way.
#[test]
fn two_that_set_off_for_home_in_a_canal_both_come_there() {
    let out: [&[[i64; 2]]; 2] = [&[[34_000, -102_500]], &[[22_000, -102_500]]];
    meet_in_a_canal("way-canal-in", &SHORT, out, false);
}

/// However long it is: one goes back all the way along it.
#[test]
fn two_that_set_off_for_home_in_a_long_canal_both_come_there() {
    let out: [&[[i64; 2]]; 2] = [&[[22_500, -114_000]], &[[-22_500, -114_000]]];
    meet_in_a_canal("way-canal-long", &LONG, out, false);
}

/// Where it is as narrow at both homes, neither can: both are told so, and wait until there is room. The way home of the one
/// that went out round the other leads into a raft, and the other lies nearer to it than that. They are short enough to lie
/// across the canal, as a boat does at home, and to turn in it.
#[test]
fn two_that_can_not_let_each_other_by_are_both_told_so() {
    let out: [&[[i64; 2]]; 2] = [&[[22_500, -114_000]], &[[-22_500, -114_000]]];
    let shut = Canal {
        raft: [65_000, 4_500],
        boat: 1_100,
        ..LONG
    };
    meet_in_a_canal("way-canal-shut", &shut, out, true);
}

/// Water between two boats' homes, and how it is made a canal 3 m wide: a raft on each side of its middle line, from there
/// to the bank, half its length and width, mm. `boat` is half the length of either boat.
struct Canal {
    water: [i64; 4],
    homes: [[i64; 2]; 2],
    middle: [i64; 2],
    raft: [i64; 2],
    boat: i64,
}

/// Two boats go out by these points, a canal is laid about where each comes by the other's end, and both land. With `shut`,
/// neither has a place to let the other by in it, and it is a canal no longer once both were told so.
fn meet_in_a_canal(name: &str, canal: &Canal, out: [&[[i64; 2]]; 2], shut: bool) {
    let y = seeded_with(name, &[("pond", canal.water)]);
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let mut ben = Hand::new(&y.socket, &y.w, y.w.souls[1]);
    let [west, east] = canal.homes;
    let a = y.makes(1, &skiff("skiff", canal.boat), west);
    let b = y.makes(50, &skiff("dory", canal.boat), east);
    y.boards(&mut ada, a);
    y.boards(&mut ben, b);
    // Each at the other's end, one after the other.
    for (soul, boat, ends) in [(&mut ada, a, out[0]), (&mut ben, b, out[1])] {
        for &to in ends {
            y.steers(soul, boat, to);
            y.apart_until(&[a, b], "out", || y.there(boat, to));
        }
    }
    // The canal is theirs alone: a raft is laid on no punt, and none on its round is shut in with them.
    let punts = y.on_rounds().into_iter().map(|id| Op::Remove {
        node: Ref::Node(id),
    });
    let punts: Vec<Op> = punts.collect();
    let got = member_bay::try_edit_from(&y.w, &y.socket, y.author, 90, &punts, true);
    assert_eq!(got.kind, 1, "{got:?}");
    let [long, wide] = canal.raft;
    let raft = skiff("raft", wide)
        .replace("[1500,", &format!("[{},", 2 * long))
        .replace("[0,0,700,", &format!("[0,0,{long},"));
    let [x, z] = canal.middle;
    let off = 1_500 + wide;
    let one = y.makes(120, &raft, [x, z - off]);
    let two = y.makes(170, &raft.replace("yard:raft", "yard:float"), [x, z + off]);
    let all = [a, b, one, two];
    y.lands(&mut ada, a);
    y.lands(&mut ben, b);
    // Each goes home the way it came, round the other where it went round it.
    for boat in [a, b].into_iter().filter(|_| shut) {
        let way = y.course(boat).unwrap().stations;
        let way = way.iter().map(|s| [s.at.x, s.at.z].map(|v| v / 1_000));
        println!("home, mm: {:?}", way.collect::<Vec<_>>());
    }
    let both = || y.waits(a) && y.waits(b);
    y.apart_until(&all, "in the canal", both);
    let mut all = all.to_vec();
    if shut {
        let told = || y.neither(a) && y.neither(b);
        y.apart_until(&all, "neither can", told);
        assert!(both(), "both wait on");
        y.edit(
            230,
            Op::Remove {
                node: Ref::Node(two),
            },
        );
        all.pop();
    }
    let home = || y.there(a, west) && y.there(b, east);
    y.apart_until(&all, "home", home);
    for boat in [a, b] {
        assert_eq!(y.neither(boat), shut, "told that neither can");
    }
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, a);
    y.gets_off(&mut ben, b);
}
