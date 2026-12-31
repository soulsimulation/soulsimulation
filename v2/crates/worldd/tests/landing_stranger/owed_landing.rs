// #9493: a load whose last carrier goes before the world knows where it may land still comes down.

/// Waits until crew `crew`'s load is on its way down.
fn going_down(c: &Case, crew: Id) {
    let end = Instant::now() + Duration::from_secs(20);
    let said = || {
        let parts = logged(&c.w);
        let events = parts.iter().flat_map(|p| &p.effects);
        events.flat_map(|e| e.events.iter().flatten()).any(|v| {
            v.name.as_str() == "souls:carry-track"
                && v.fields.get(&1) == Some(&crew.to_value())
                && matches!(v.fields.get(&3), Some(Value::Text(p)) if p.as_str() == "souls:set-down")
        })
    };
    while !said() {
        assert!(Instant::now() < end, "the load never started down");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The load lies on the ground at its foot, within `secs`.
fn comes_down(c: &Case, load: &str, secs: u64) {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let (parent, slot, at) = where_is(&c.w, c.nodes[load]);
        if (parent, slot) == (Some(c.w.ground), None) && at.y < 100_000 {
            return;
        }
        let place = (parent == Some(c.w.ground), slot, at);
        assert!(Instant::now() < end, "the load stays up: {place:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Soul 2 is walking, so whatever was judged with it standing is out of date.
fn passes_by(c: &mut Case) {
    let at = c.at(2);
    c.hands[2].walk_to(c.w.ground, Vec3::new(at.x, 0, at.z - 6 * M));
    let end = Instant::now() + Duration::from_secs(5);
    while c.at(2) == at {
        assert!(Instant::now() < end, "Soul 2 never set off");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// While this file is there no landing's judgment comes back, and none at all while it holds a word.
fn no_judgment(c: &Case) -> PathBuf {
    c.socket.with_file_name("landing-held")
}

/// The judgments come back again.
fn judged_again(c: &Case) {
    std::fs::remove_file(no_judgment(c)).unwrap();
}

/// A crew whose load is on its way down after its first carrier went, somebody walking by, and no judgment of its
/// landing coming back from then on ([`judged_again`]).
fn half_gone(tag: &str, envs: &[(&str, &str)], go: impl FnOnce(&mut Case)) -> (Case, Id) {
    let mut c = Case::new(tag);
    let held = no_judgment(&c);
    std::fs::write(&held, "").unwrap();
    let held = held.to_str().unwrap();
    restart_with(
        &mut c,
        &[envs, &[("WORLDD_TEST_LANDING_HELD", held)]].concat(),
    );
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(-4 * M, 8 * M));
    go(&mut c);
    going_down(&c, crew);
    std::fs::write(held, "all").unwrap();
    passes_by(&mut c);
    (c, crew)
}

/// `first` has left the world, its load is on its way down and somebody walks by.
fn one_retired(tag: &str, first: usize) -> (Case, Id) {
    half_gone(tag, &[], |c| {
        c.hands[first].send_to("life:leave", None, BTreeMap::new());
        let got = socket_end(&mut c.hands[first].s);
        assert_eq!(got.kind, 1, "{got:?}");
    })
}

/// Whether the Soul still has its body.
fn has_body(c: &Case, soul: usize) -> bool {
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    (t.links_at(c.w.souls[soul]).iter()).any(|e| t.ty(e).as_str() == "souls:body-of")
}

/// The last carrier leaves the world too: it is told at once that its leave is accepted, sent again it is the same
/// leave, and it leaves once the load is down.
#[test]
fn i9493_the_last_carrier_retires_while_somebody_walks_by() {
    for [first, last] in [[0, 1], [1, 0]] {
        let (mut c, _) = one_retired("owed-retire", first);
        let asked = Instant::now();
        c.hands[last].send_to("life:leave", None, BTreeMap::new());
        let told = socket_answer(&mut c.hands[last].s);
        println!("answered after {:?}", asked.elapsed());
        assert_eq!(told.kind, 3, "accepted: {told:?}");
        let sent = c.hands[last].last.clone();
        c.hands[last].send_bytes(sent);
        judged_again(&c);
        for _ in 0..2 {
            let got = socket_end(&mut c.hands[last].s);
            assert_eq!(got.kind, 1, "{got:?}");
        }
        println!("left after {:?}", asked.elapsed());
        comes_down(&c, "crate", 5);
        assert!(!has_body(&c, last));
    }
}

/// The world is killed while an accepted leave waits: sent again, it is the same leave, and the load comes down.
#[test]
fn i9493_an_accepted_leave_goes_on_after_a_restart() {
    let (mut c, _) = one_retired("owed-retire-restart", 0);
    c.hands[1].send_to("life:leave", None, BTreeMap::new());
    let got = socket_answer(&mut c.hands[1].s);
    assert_eq!(got.kind, 3, "accepted: {got:?}");
    // The row that keeps it goes out with the next thing the world writes.
    std::thread::sleep(Duration::from_millis(200));
    let sent = c.hands[1].last.clone();
    c.process.take();
    assert!(has_body(&c, 1), "it had not left yet");
    restart_with(&mut c, &[]);
    c.hands[1].send_bytes(sent);
    let got = socket_end(&mut c.hands[1].s);
    assert_eq!(got.kind, 1, "{got:?}");
    comes_down(&c, "crate", 8);
    assert!(!has_body(&c, 1));
}

/// The intents the world's log says it was handed, in order, and the hash of what the world did.
fn handed(w: &Seeded) -> (Vec<Id>, [u8; 32]) {
    use sim::recorder::{self, Input};
    let log = std::fs::read(w.dir.join("log")).unwrap();
    let records = sim::log::recover(&log).unwrap().records;
    let ids = recorder::inputs(&records).unwrap().into_iter();
    let ids = ids.flat_map(|(_, inputs)| inputs).filter_map(|i| match i {
        Input::Intent { id, .. } => Some(id),
        _ => None,
    });
    (ids.collect(), recorder::effect_hash(&records))
}

/// The zone where it is between noon and one at UTC second `utc`: light, weather and date next change there at two, so
/// for an hour at least the time of day writes nothing into a world.
fn noon_zone(utc: i64) -> String {
    // The database's own sign: `Etc/GMT-5` is five hours ahead.
    match 12 - utc.div_euclid(3600).rem_euclid(24) {
        0 => "Etc/GMT".to_owned(),
        ahead => format!("Etc/GMT{:+}", -ahead),
    }
}

/// #12271: from its next start on it is noon in `w`, so that two of its starts can be compared whole.
fn at_noon(w: &Seeded) {
    let file = w.dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    top.retain(|(key, _)| key != "time_zone");
    let zone = noon_zone(answers::now() / 1_000_000);
    top.push(("time_zone".into(), json::Value::s(&zone)));
    std::fs::write(file, meta.to_json()).unwrap();
}

/// How long the light, the weather and the date of `s` stay as they are after `now`, µs.
fn sky_stays(w: &Seeded, s: &replica::effects::State, now: i64) -> i64 {
    use replica::sky::{F_DAY_NEXT, F_LIGHT_NEXT, F_WEATHER_NEXT, as_int};
    let next = |f| as_int(&s.nodes[&w.root].fields[&f]).expect("a time");
    let first = [F_LIGHT_NEXT, F_WEATHER_NEXT, F_DAY_NEXT].map(next);
    first.into_iter().min().unwrap() - now
}

/// #12271: in every hour of the day there is such a zone.
#[test]
fn i12271_somewhere_it_is_noon() {
    let zones: Vec<_> = (0..24).map(|h| noon_zone(h * 3600)).collect();
    assert_eq!(zones[0], "Etc/GMT-12");
    assert_eq!([&zones[12], &zones[23]], ["Etc/GMT", "Etc/GMT+11"]);
    assert_eq!(noon_zone(3599), zones[0]);
    let differ: std::collections::BTreeSet<_> = zones.iter().collect();
    assert_eq!(differ.len(), 24);
}

/// A build before this one records an accepted leave a second time under its number when its owner sends it again after
/// a switch back. Every start since reads such a log: the leave is done once, the world is the one it was, and no
/// number is given twice.
#[test]
fn i9493_a_leave_recorded_twice_is_one_leave() {
    use sim::recorder::{self, Input};
    let (mut c, _) = one_retired("owed-recorded-twice", 0);
    c.hands[1].send_to("life:leave", None, BTreeMap::new());
    let got = socket_answer(&mut c.hands[1].s);
    assert_eq!(got.kind, 3, "accepted: {got:?}");
    std::thread::sleep(Duration::from_millis(200));
    let sent = c.hands[1].last.clone();
    c.process.take();
    let leave = *handed(&c.w).0.last().unwrap();
    let before = handed(&c.w);
    let store = sim::log::FileStore::open(&c.w.dir.join("log")).unwrap();
    let (mut log, found) = sim::log::Log::open(store, 1).unwrap();
    let last = recorder::inputs(&found.records).unwrap().last().unwrap().0;
    let again = Input::Intent {
        id: leave,
        soul: body_of(&c.w, c.w.souls[1]),
        verb: Name::new("life:leave").unwrap(),
        words: None,
    };
    recorder::append(&mut log, last + 1, &[again]).unwrap();
    drop(log.close());
    let twice = handed(&c.w);
    assert_eq!(twice.0.iter().filter(|i| **i == leave).count(), 2);
    assert_eq!(twice.1, before.1, "an input is not an effect");
    restart_with(&mut c, &[]);
    c.hands[1].send_bytes(sent);
    let got = socket_end(&mut c.hands[1].s);
    assert_eq!(got.kind, 1, "{got:?}");
    comes_down(&c, "crate", 8);
    assert!(!has_body(&c, 1));
    let is = |c: &Case| served_copy(&c.w).0.tree().to_state();
    // What the kill cut short is over after one start.
    at_noon(&c.w);
    restart_stranger(&mut c);
    c.process.take();
    let was = is(&c);
    let quiet = sky_stays(&c.w, &was, answers::now());
    assert!(quiet > 50 * 60 * 1_000_000, "SETUP: for {quiet} µs");
    for _ in 0..2 {
        restart_stranger(&mut c);
        c.process.take();
        assert_eq!(is(&c), was, "a start changes nothing of it");
    }
    restart_stranger(&mut c);
    c.walk(2, p(-6 * M, 8 * M));
    let (ids, _) = handed(&c.w);
    let given: std::collections::BTreeSet<Id> = ids.iter().copied().collect();
    assert_eq!(given.len() + 1, ids.len(), "only the leave is there twice");
}

/// Tells the world which of the three clients are here.
fn here_are(c: &Case, socket: &mut UnixStream, on: [bool; 3]) {
    let rows: Vec<(String, bool)> = (c.w.souls.iter().zip(on))
        .map(|(s, on)| {
            let scope = replica::encode::to_hex(&s.scope().0);
            (format!("soul-{scope}-{}", s.counter()), on)
        })
        .collect();
    let frame = worldd::away::frame(&rows, true);
    let long = u32::try_from(frame.len()).unwrap();
    socket.write_all(&long.to_be_bytes()).unwrap();
    socket.write_all(&frame).unwrap();
}

const SOON: &[(&str, &str)] = &[("WORLDD_GONE_AFTER_MS", "1500")];

/// Both clients are lost, the second half a second after the first, or both told in one frame.
fn both_lost(tag: &str, at_once: bool) -> (Case, Id, UnixStream) {
    let mut socket = None;
    let (c, crew) = half_gone(tag, SOON, |c| {
        let mut s = connect_socket(&c.socket);
        here_are(c, &mut s, [true, true, true]);
        std::thread::sleep(Duration::from_millis(300));
        if !at_once {
            here_are(c, &mut s, [false, true, true]);
            std::thread::sleep(Duration::from_millis(500));
        }
        here_are(c, &mut s, [false, false, true]);
        socket = Some(s);
    });
    (c, crew, socket.unwrap())
}

#[test]
fn i9493_the_last_client_is_lost_while_somebody_walks_by() {
    for (tag, at_once) in [("owed-lost", false), ("owed-lost-at-once", true)] {
        let (c, crew, _socket) = both_lost(tag, at_once);
        let stood = [c.at(0), c.at(1)];
        // Both have been away for long enough by now, and the load may not be left.
        std::thread::sleep(Duration::from_secs(2));
        judged_again(&c);
        comes_down(&c, "crate", 8);
        let end = Instant::now() + Duration::from_secs(20);
        while !members_of(&c.w, crew).is_empty() {
            assert!(Instant::now() < end, "the lost clients never left the crew");
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!([c.at(0), c.at(1)], stood, "nobody was moved");
    }
}

/// The world is killed while the last lost client's body still has the load.
#[test]
fn i9493_a_load_still_to_land_comes_down_after_a_restart() {
    let (mut c, _, _socket) = both_lost("owed-restart", false);
    std::thread::sleep(Duration::from_millis(500));
    restart_stranger(&mut c);
    comes_down(&c, "crate", 8);
}

/// No place near can take the load, and both clients are lost: it stays in the last one's hands, not in the air with
/// nobody, and comes down once the stranger under it has walked off. So too when the world was killed and started again
/// without them.
#[test]
fn i9493_a_load_with_no_clear_ground_comes_down_once_there_is_some() {
    for restarted in [false, true] {
        let tag = ["owed-no-ground", "owed-no-ground-restart"][usize::from(restarted)];
        let (mut c, crew, stood) = held_over_a_stranger(tag, SOON);
        if restarted {
            restart_with(&mut c, SOON);
        }
        let mut socket = connect_socket(&c.socket);
        if !restarted {
            here_are(&c, &mut socket, [true, true, true]);
            std::thread::sleep(Duration::from_millis(300));
        }
        here_are(&c, &mut socket, [false, false, true]);
        // A start says it before it listens, among the lines already read.
        if !restarted {
            let process = c.process.as_ref().unwrap();
            process.line("worldd: carry.no-clear-ground", 20);
        }
        std::thread::sleep(Duration::from_secs(4));
        assert!(!members_of(&c.w, crew).is_empty(), "the last one holds on");
        let (parent, _, _) = where_is(&c.w, c.nodes["crate"]);
        assert_eq!(parent, Some(crew), "the load is held");
        assert_eq!(c.at(2), stood, "the stranger was not moved");
        c.walk(2, Vec3::new(stood.x - 2 * M, 0, stood.z));
        comes_down(&c, "crate", 10);
    }
}

/// Nobody is in `crew` any more, and the load lies on the ground with nobody's hands on it.
fn left_and_down(c: &Case, crew: Id, load: &str) {
    assert_eq!(members_of(&c.w, crew), Vec::<Id>::new(), "both have left");
    let (parent, slot, at) = where_is(&c.w, c.nodes[load]);
    assert_eq!(
        (parent, slot, at.y),
        (Some(c.w.ground), None, 0),
        "the load lies on the ground"
    );
}

/// Both holders of a crate ask to leave with Soul 2 standing under it, and both leaves wait.
fn both_wait_to_leave(tag: &str) -> (Case, Id, Vec3) {
    let mut c = Case::under_load(tag);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let (a, b) = (c.at(0), c.at(1));
    let center = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
    c.walk(2, center);
    for hand in [0, 1] {
        c.hands[hand].send("activity:leave", crew, BTreeMap::new());
    }
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(members_of(&c.w, crew).len(), 2, "both leaves wait");
    (c, crew, Vec3::new(center.x + 3 * M, 0, center.z))
}

/// Each holder's leave is done.
fn both_left(c: &mut Case) {
    for hand in [0, 1] {
        let got = socket_end(&mut c.hands[hand].s);
        assert_eq!(got.kind, 1, "each leave is done: {got:?}");
    }
}

/// #9586: both holders' leaves wait for a body under the load. Once it has stepped aside both go through, and the load
/// comes down: it is never left up with nobody holding it. Before, the last holder was let go in the moment between the
/// refusal of the place straight down (the body still close) and the asking for a place beside, and the load stayed up.
#[test]
fn i9586_a_load_both_holders_wait_to_leave_comes_down_once_the_place_is_clear() {
    let (mut c, crew, aside) = both_wait_to_leave("both-leave-in-the-air");
    c.walk(2, aside);
    comes_down(&c, "crate", 20);
    both_left(&mut c);
    left_and_down(&c, crew, "crate");
}

/// #9586, a control (it held before too): both holders ask to leave at once with nobody near. The load comes down and
/// both have left.
#[test]
fn i9586_both_holders_leaving_at_once_on_clear_ground_set_the_load_down() {
    let mut c = Case::under_load("both-leave-clear");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    for hand in [0, 1] {
        c.hands[hand].send("activity:leave", crew, BTreeMap::new());
    }
    comes_down(&c, "crate", 20);
    both_left(&mut c);
    left_and_down(&c, crew, "crate");
}

/// #9586: both leaves wait, the world restarts, each asks again by the same request as its gateway would, and the body
/// steps aside. The load comes down and both have left. Before #9652 this failed by chance, when the body was sent off
/// while the load was going down there.
#[test]
fn i9586_a_load_both_holders_wait_to_leave_comes_down_after_a_restart_too() {
    let (mut c, crew, aside) = both_wait_to_leave("both-leave-restart");
    let asked = [0, 1].map(|hand: usize| c.hands[hand].last.clone());
    c.restart();
    for hand in [0, 1] {
        c.hands[hand].send_bytes(asked[hand].clone());
    }
    // A restarted world may find the load a place beside the body first, there where it is sent: then it need not go.
    let went = c.aim(2, aside);
    assert!(
        went.kind == 1 || went.why.contains("goal-unreachable"),
        "it goes, or the load lies there: {went:?}"
    );
    comes_down(&c, "crate", 20);
    both_left(&mut c);
    left_and_down(&c, crew, "crate");
}

/// The place beside that the world named for `crew`'s load as it went down: how far from where it was held, µm.
fn place_beside(c: &Case, crew: Id) -> Vec3 {
    let int = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).unwrap(),
        Value::Nint(n) => -1 - i64::try_from(*n).unwrap(),
        other => panic!("not a number: {other:?}"),
    };
    let parts = logged(&c.w);
    let events = parts.iter().flat_map(|p| &p.effects);
    let said = events
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:set-down-waiting")
        .filter(|v| v.fields.get(&1) == Some(&crew.to_value()))
        .filter_map(|v| v.fields.get(&7))
        .next_back();
    match said {
        Some(Value::Array(xz)) => Vec3::new(int(&xz[0]), 0, int(&xz[1])),
        other => panic!("no place beside was named: {other:?}"),
    }
}

/// #9652: Soul 2 is sent through the place a load is going down to, to `goal`, while no landing's judgment comes back.
/// It comes no nearer to that place than the landing needs, the load comes down, and its walk goes on round it to its
/// end. Before, it was let in to where the load waits for whoever stands there and was stopped by the load, for good.
fn walks_through_the_landing(c: &mut Case, crew: Id, goal: Vec3) {
    going_down(c, crew);
    let first = logged(&c.w).len();
    c.hands[2].walk_to(c.w.ground, goal);
    // Long enough for the load to be at its lowest and the walk to have gone as far as it may.
    std::thread::sleep(Duration::from_secs(2));
    let (parent, ..) = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(parent, Some(crew), "the load is not down yet");
    judged_again(c);
    comes_down(c, "crate", 20);
    let went = socket_end(&mut c.hands[2].s);
    assert_eq!(went.kind, 1, "it goes round to the end: {went:?}");
    let ends = c.at(2);
    assert!(distance(ends, goal) < 50_000, "{ends:?}, not {goal:?}");
    // The ground cut round the load, less a millimetre of its grid.
    let room = (sim::ground::HUMAN_RADIUS + sim::ground::CUT_ROOM - 1) * 1000;
    let near = nearest(c, first, [300_000, M], axes_of(&c.w, c.nodes["crate"]));
    assert!(near >= room, "it came within {near} um of the place");
}

/// A crew with the crate up and Soul 2 `aside` of its middle, in a world whose landings' judgments a test can hold.
fn crew_with_a_walker(tag: &str, aside: i64) -> (Case, Id, Vec3) {
    let mut c = Case::under_load(tag);
    let held = no_judgment(&c);
    std::fs::write(&held, "").unwrap();
    let held = held.to_str().unwrap();
    restart_with(&mut c, &[("WORLDD_TEST_LANDING_HELD", held)]);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let (a, b) = (c.at(0), c.at(1));
    let middle = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
    c.walk(2, Vec3::new(middle.x + aside, 0, middle.z));
    (c, crew, middle)
}

/// A control (it held before #9652 too): a holder asks for the set-down, and Soul 2, 400 mm beside the load, is sent
/// through under it.
#[test]
fn i9652_a_walker_goes_round_a_load_being_set_down() {
    let (mut c, crew, middle) = crew_with_a_walker("walk-at-set-down", 700_000);
    c.hands[1].send("carry:set-down", crew, BTreeMap::new());
    walks_through_the_landing(
        &mut c,
        crew,
        Vec3::new(middle.x - 3 * M, 0, middle.z),
    );
}

/// A holder leaves the world, Soul 2 stands under the load, and it goes down to a place beside. Soul 2 is sent there.
#[test]
fn i9652_a_walker_goes_round_a_load_that_goes_down_beside_it() {
    let (mut c, crew, middle) = crew_with_a_walker("walk-at-beside", 0);
    c.hands[1].send_to("life:leave", None, BTreeMap::new());
    let got = socket_end(&mut c.hands[1].s);
    assert_eq!(got.kind, 1, "{got:?}");
    going_down(&c, crew);
    let to = place_beside(&c, crew);
    let goal = Vec3::new(middle.x + 4 * to.x, 0, middle.z + 4 * to.z);
    walks_through_the_landing(&mut c, crew, goal);
}

/// The same after a restart, with both holders' leaves waiting (#9586's case, that failed by chance): both leave.
#[test]
fn i9652_a_walker_goes_round_a_load_that_goes_down_beside_it_after_a_restart() {
    let (mut c, crew, aside) = both_wait_to_leave("walk-at-beside-restart");
    let middle = Vec3::new(aside.x - 3 * M, 0, aside.z);
    let asked = [0, 1].map(|hand: usize| c.hands[hand].last.clone());
    let held = no_judgment(&c);
    std::fs::write(&held, "").unwrap();
    let held = held.to_str().unwrap();
    restart_with(&mut c, &[("WORLDD_TEST_LANDING_HELD", held)]);
    for hand in [0, 1] {
        c.hands[hand].send_bytes(asked[hand].clone());
    }
    going_down(&c, crew);
    let to = place_beside(&c, crew);
    let goal = Vec3::new(middle.x + 4 * to.x, 0, middle.z + 4 * to.z);
    walks_through_the_landing(&mut c, crew, goal);
    both_left(&mut c);
    left_and_down(&c, crew, "crate");
}
