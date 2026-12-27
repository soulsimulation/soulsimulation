//! #11169, served: a ride whose kind a creator defined in the running world carries people as the library's do: it goes
//! by itself, they get on where it stands and off where it stands again, also after a restart while somebody is on it.
//! A bench of the same shape whose kind says no `ride` stays where it is and is got off at any time.

use super::*;
use replica::schedule::F_SEAT_COURSES;
use sim::courses::Table;

/// Four chairs round a mast, 2 m out. `RIDE` is how it carries people, or nothing: then it is a round bench.
const ROUND: &str = r#"{"format":"souls-entry/1","kind":"yard:NAME","owner":"thing",
  "points":{"gate":{"role":"stand","at_mm":[0,0,3200],"yaw_mdeg":180000},"back":{"role":"stand","at_mm":[0,0,-3200]}},
  "slots":{"east":{"admits":"body","posture":"sit","most":1,"at_mm":[2000,450,0],"yaw_mdeg":0,"stand":"gate"},
    "north":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,2000],"yaw_mdeg":270000,"stand":"gate"},
    "west":{"admits":"body","posture":"sit","most":1,"at_mm":[-2000,450,0],"yaw_mdeg":180000,"stand":"back"},
    "south":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,-2000],"yaw_mdeg":90000,"stand":"back"}},
  "geometry":{"bounds_mm":[5000,2600,5000],"solids_mm":[[0,0,150,150,0,0,2600]]},
  "forms":{"ride":{"who":"anyone","starts":"act",
      "takes":{"seat":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},
      "needs":[{"need":"slot_free","slot":{"arg":"seat"}}],
      "steps":[{"step":"walk_to","point":{"arg":"seat"}},{"step":"sit","slot":{"arg":"seat"}}],
      "effects":[{"change":"reparent","what":"actor","into":{"arg":"seat"},"event":"got_on"}]}}RIDE}"#;
const GOES_ROUND: &str = r#","ride":{"seats":["east","north","west","south"],"stops":["gate","back"],"returns":false,"start":"ride","speed_mm_s":1000,"ground":"level"}"#;

/// Where it stands, mm.
const SQUARE: [i64; 2] = [-14_000, -108_000];
const S: i64 = 1_000_000;

fn round(name: &str, ride: &str) -> String {
    ROUND.replace("NAME", name).replace("RIDE", ride)
}

impl Shore {
    fn now(&self) -> i64 {
        world_tick(&self.w) * TICK_US
    }

    /// The runs of the seats of `thing`, by seat, as it stores them for the page.
    fn seats(&self, thing: Id) -> BTreeMap<u64, Table> {
        let Some(Value::Map(m)) = self.field(thing, F_SEAT_COURSES) else {
            return BTreeMap::new();
        };
        let table = |v| Course::read(v).expect("a run").load().expect("it loads");
        m.iter().map(|(k, v)| (*k, table(v))).collect()
    }

    /// The seat of `thing` that the body of `soul` is in.
    fn seat_of(&self, soul: &Hand, thing: Id) -> Option<u64> {
        let body = body_of(&self.w, soul.soul);
        let (copy, _) = served_copy(&self.w);
        let n = copy.tree().node(copy.tree().handle(body)?)?;
        (n.parent() == Some(thing)).then(|| n.slot()).flatten()
    }

    /// Runs the world until `when` holds, two minutes at most.
    fn runs_until(&self, what: &str, when: &dyn Fn() -> bool) {
        let from = world_tick(&self.w);
        while !when() {
            let waited = world_since(&self.w, from);
            assert!(waited < Duration::from_secs(120), "{what}");
            pass(&self.w, Duration::from_millis(500));
        }
    }
}

/// How long the seat on `t` stands from `now` on, seconds: 0 while it goes.
fn stands(t: &Table, now: i64) -> i64 {
    let stop = t.stopped(now).ok().flatten();
    stop.map_or(0, |s| s.left / S)
}

#[test]
fn a_ride_of_a_creators_own_kind_carries_people() {
    let y = seeded("own-ride");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let ride = y.makes(1, &round("whirl", GOES_ROUND), SQUARE);
    y.runs_until("its seats run", &|| y.seats(ride).len() == 4);
    let seats = y.seats(ride);
    y.runs_until("it has just come to a stand", &|| {
        stands(&seats[&1], y.now()) > 25
    });
    let got = ada.act("eden:ride", ride, BTreeMap::new());
    assert_eq!(got.kind, 1, "onto it: {got:?}");
    let seat = y.seat_of(&ada, ride).expect("in a seat of it");
    let place = |now: i64| seats[&seat].at(now).expect("on its way").0;
    let boarded = place(y.now());

    // It goes, she with it, and nobody gets off while it does.
    y.runs_until("it goes", &|| stands(&seats[&seat], y.now()) == 0);
    pass(&y.w, Duration::from_secs(3));
    let gone = place(y.now());
    let far = [gone.x - boarded.x, gone.z - boarded.z].map(|d| d / 1_000);
    assert!(far[0].abs().max(far[1].abs()) > 1_000, "carried: {far:?}");
    ada.send_to("eden:rise", None, BTreeMap::new());
    let got = socket_end(&mut ada.s);
    assert_ne!(got.kind, 1, "off while it goes: {got:?}");
    assert_eq!(y.seat_of(&ada, ride), Some(seat));

    // The world is stopped meanwhile: she sits where she sat, it goes on, and she gets off where it stands.
    drop((ada, server));
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 1_000;
    assert_eq!(y.seats(ride), seats, "the same runs");
    assert_eq!(y.seat_of(&ada, ride), Some(seat), "in her seat");
    y.runs_until("it stands", &|| stands(&seats[&seat], y.now()) > 5);
    y.gets_off(&mut ada, ride);

    // And on again, from the start on.
    y.runs_until("it has just come to a stand", &|| {
        stands(&seats[&1], y.now()) > 25
    });
    let got = ada.act("eden:ride", ride, BTreeMap::new());
    assert_eq!(got.kind, 1, "onto it again: {got:?}");
}

#[test]
fn a_round_bench_of_a_creators_own_goes_nowhere() {
    let y = seeded("own-bench");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let bench = y.makes(1, &round("bench", ""), SQUARE);
    let got = ada.act("eden:ride", bench, BTreeMap::new());
    assert_eq!(got.kind, 1, "onto it: {got:?}");
    pass(&y.w, Duration::from_secs(35));
    assert!(y.seats(bench).is_empty(), "nothing of it runs");
    y.gets_off(&mut ada, bench);
}
