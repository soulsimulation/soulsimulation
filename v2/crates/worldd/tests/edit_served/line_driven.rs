//! #10926, served: the shipped bus, which goes only while somebody sits at its wheel. With nobody there it stands at its
//! stop and nothing of it is written; it is got on there all the same, and whoever does is told; nobody is put at the
//! wheel unasked. Driven, it takes its riders on. Its driver off, or away, it comes to its next stop and stays there. And a
//! bus under way without a driver as its world starts with this entry comes to its next stop with everybody in it.

use super::*;

/// The number of its place at the wheel.
const WHEEL: u64 = 4;
const DRIVE: &str = "eden:take_the_wheel";

/// Where the shipped entries are.
fn kinds() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds")
}

fn driven(tag: &str, souls: u64) -> Line {
    seeded_as(tag, &ALL, &[], (0, BUS, souls))
}

/// Whether the line says that it stands at its stop with nobody at its wheel, and promises no time.
fn stands(c: &Calls) -> bool {
    c.at.is_some() && c.alone == Some(WHEEL) && c.waits == Some((None, None))
}

/// For `s` seconds from now it stands where it does, and nothing of it is written.
fn stays(l: &Line, s: u64) {
    let (at, from) = (where_is(&l.w, l.bus), logged_all(&l.w).len());
    pass(&l.w, Duration::from_secs(s));
    assert_eq!(
        l.entries(from),
        Vec::<Vec<Change>>::new(),
        "nothing written"
    );
    assert_eq!(where_is(&l.w, l.bus), at, "it stands");
}

/// The words of the last entry that says of one act how it ended.
fn told(l: &Line) -> String {
    let text = |v: &Value| match v {
        Value::Text(t) => Some(t.as_str().to_owned()),
        Value::Bytes(b) => String::from_utf8(b.clone()).ok(),
        _ => None,
    };
    let parts = logged_all(&l.w);
    let events = (parts.iter().flat_map(|p| &p.effects)).filter_map(|e| e.events.as_ref());
    let mut ends = (events.flatten()).filter(|e| e.name.as_str() == answers::FORM_ENDED);
    let last = ends.next_back().expect("an act has ended");
    last.fields.get(&8).and_then(text).unwrap_or_default()
}

#[test]
fn i10926_a_bus_goes_only_with_somebody_at_its_wheel() {
    let l = driven("line-wheel", 5);
    let (_server, _) = l.serve_in(
        &[],
        &[
            ("WORLDD_TEST_CLOCK", "1"),
            ("WORLDD_TEST_MAP", "1"),
            ("WORLDD_GONE_AFTER_MS", "2000"),
        ],
    );
    let souls = l.w.souls.clone();
    let mut hands: Vec<Hand> = (souls.iter())
        .map(|s| Hand::new(&l.socket, &l.w, *s))
        .collect();
    let bodies: Vec<Id> = (hands.iter_mut().zip(0..))
        .map(|(h, k)| goes(&l, h, [EDGES[1] + 6_000 + 900 * k, -98_000]))
        .collect();

    // Put down between two stops, it has come to the next by itself, and stands there: a quarter of an hour on too.
    let said = l.until("it stands at a stop", stands);
    assert_eq!(said.calls[said.at.unwrap()].stop, l.ids["stop_1"]);
    stays(&l, 900);

    // Three get on. Each has a rider's place, though the wheel is free, and is told that nobody drives and how to.
    let bus = replica::world_model::show(l.bus);
    let ask = "seat_4 is free, and the act take_the_wheel takes it";
    let mut seats = BTreeSet::new();
    for k in 0..3 {
        seats.insert(boards(&l, &mut hands[k], bodies[k]));
        let words = told(&l);
        println!("#10926 told as they are aboard: {words}");
        assert!(
            words.contains(&format!("nobody drives {bus} now")) && words.contains(ask),
            "{words}"
        );
    }
    assert_eq!(seats, BTreeSet::from([1, 2, 3]), "none at the wheel");
    // The fourth finds the wheel alone free: they are not put there, and hear how it is taken.
    for verb in ["eden:board", "eden:sit"] {
        let got = hands[3].act(verb, l.bus, BTreeMap::new());
        println!(
            "#10926 {verb} with the wheel alone free: {} {}",
            got.reason, got.detail
        );
        assert_eq!(got.kind, 2, "{verb}: {got:?}");
        assert_eq!(got.reason, sim::slots::PLACE_BY_NAME, "{verb}: {got:?}");
        assert!(got.detail.contains(ask), "{verb}: {got:?}");
    }
    stays(&l, 60);

    // They take the wheel by the act's name alone, no bus named, and it goes on. A rider gets off at the second stop, which it leaves again by itself.
    let got = alone(&mut hands[3], DRIVE);
    assert_eq!(got.kind, 1, "at the wheel: {got:?}");
    assert_eq!(l.seat(bodies[3]).1, Some(WHEEL));
    // The answer names the bus it was, and says nothing of a driver that is missing.
    let words = told(&l);
    assert!(words.contains("open_bus"), "{words}");
    assert!(!words.contains("nobody drives"), "{words}");
    let twice = hands[4].act(DRIVE, l.bus, BTreeMap::new());
    println!(
        "#10926 the wheel is taken: {} {}",
        twice.reason, twice.detail
    );
    assert_eq!(twice.kind, 2, "one drives it: {twice:?}");
    let said = l.at("stop_2");
    assert_eq!((said.alone, said.waits), (None, None));
    let rose = alone(&mut hands[0], "eden:rise");
    assert_eq!(rose.kind, 1, "off at the second stop: {rose:?}");
    let far = l.off_stop(bodies[0], "stop_2");
    assert!(far < 4_000, "{far} mm from the stop");

    // Between two stops the driver cannot get off; at the next they do, and the bus stays with its riders.
    l.between(3_000);
    let rose = alone(&mut hands[3], "eden:rise");
    assert_eq!(
        (rose.kind, rose.reason.as_str()),
        (2, "boarding-frame-away")
    );
    l.at("stop_3");
    let rose = alone(&mut hands[3], "eden:rise");
    assert_eq!(rose.kind, 1, "the driver gets off: {rose:?}");
    let said = l.until("it stands", stands);
    assert_eq!(said.calls[said.at.unwrap()].stop, l.ids["stop_3"]);
    pass(&l.w, Duration::from_secs(4));
    stays(&l, 300);
    let rose = alone(&mut hands[1], "eden:rise");
    assert_eq!(rose.kind, 1, "nobody is locked in: {rose:?}");

    // A rider moves up to the wheel, and their client goes away between two stops: on to the next, and it stands.
    pass(&l.w, Duration::from_secs(4));
    let rose = alone(&mut hands[2], "eden:rise");
    assert_eq!(rose.kind, 1, "{rose:?}");
    pass(&l.w, Duration::from_secs(4));
    let got = hands[2].act(DRIVE, l.bus, BTreeMap::new());
    assert_eq!(got.kind, 1, "at the wheel: {got:?}");
    let mut gateway = connect_socket(&l.socket);
    let mut client = |here: bool, whole: bool| {
        let rows: Vec<(String, bool)> = (l.w.souls.iter())
            .map(|s| {
                let scope = replica::encode::to_hex(&s.scope().0);
                let is = here || *s != l.w.souls[2];
                (format!("soul-{scope}-{}", s.counter()), is)
            })
            .collect();
        let f = worldd::away::frame(&rows, whole);
        let n = u32::try_from(f.len()).unwrap().to_be_bytes();
        gateway.write_all(&n).unwrap();
        gateway.write_all(&f).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        pass(&l.w, Duration::from_millis(100));
    };
    client(true, true);
    l.between(2_000);
    client(false, false);
    let said = l.until("nobody drives it", |c| c.alone == Some(WHEEL));
    assert!(said.at.is_none(), "it says so on its way: {said:?}");
    let said = l.until("it stands", stands);
    assert_eq!(said.calls[said.at.unwrap()].stop, l.ids["stop_4"]);
    stays(&l, 300);
    assert_eq!(l.seat(bodies[2]).1, Some(WHEEL), "they sit there still");
    // Who got off at the stop before walks to it, gets on, and is told who sits at the wheel and is away.
    boards(&l, &mut hands[1], bodies[1]);
    let (words, who) = (told(&l), replica::world_model::show(bodies[2]));
    println!("#10926 told with the driver away: {words}");
    assert!(words.contains(&format!("{who}, who sits where")), "{words}");
    // Back, they drive on.
    client(true, false);
    let said = l.at("stop_1");
    assert_eq!(said.alone, None);
    let faults: Vec<Calls> = l.said().into_iter().filter(|c| c.fault.is_some()).collect();
    assert_eq!(faults, Vec::<Calls>::new());
}

/// A bus that went by itself, under way with a rider in it as its world is served with the entry that names its wheel. It
/// comes to its next stop and stands there; the rider was not moved, and gets off. Served again it stands as it did, and
/// goes once somebody drives it.
#[test]
fn i10926_a_bus_under_way_comes_to_its_next_stop_with_its_new_entry() {
    let l = seeded("line-taken-over", &ALL);
    let (server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    let slot = boards(&l, &mut ada, a);
    l.between(3_000);
    drop(server);
    let entry = std::fs::read_to_string(kinds().join(BUS)).expect("the shipped entry");
    takes(&l, "open_bus", &entry);
    let (server, _) = l.serve(&[]);
    let before = logged_all(&l.w).len();
    let said = l.until("it stands", stands);
    assert_eq!(said.calls[said.at.unwrap()].stop, l.ids["stop_2"]);
    let (on, still, _) = l.seat(a);
    assert_eq!((on, still), (l.bus, Some(slot)), "in the same place");
    println!("#10926 {} entries until it stood", l.entries(before).len());
    stays(&l, 120);
    drop(server);
    let (_server, _) = l.serve(&[]);
    assert!(stands(&l.says()), "{:?}", l.says());
    stays(&l, 120);
    let mut ada = again(&l, &ada);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off: {rose:?}");
    let far = l.off_stop(a, "stop_2");
    assert!(far < 4_000, "{far} mm from the stop");
    let got = ada.act(DRIVE, l.bus, BTreeMap::new());
    assert_eq!(got.kind, 1, "at the wheel: {got:?}");
    let said = l.at("stop_3");
    assert_eq!((said.alone, &said.fault), (None, &None));
}

/// Release 0.200 let anybody sit where the wheel is now. Whoever does as the world is served with the new entry drives from
/// then on: the bus never stands for it, nobody is moved, and it stands once they get off.
#[test]
fn i10926_whoever_sits_in_front_as_the_new_entry_comes_drives_on() {
    let l = seeded_as("line-front", &ALL, &[], (0, &by_itself(), 4));
    let (server, _) = l.serve(&[]);
    let mut hands: Vec<Hand> = (l.w.souls.iter())
        .map(|s| Hand::new(&l.socket, &l.w, *s))
        .collect();
    let bodies: Vec<Id> = (hands.iter_mut().zip(0..))
        .map(|(h, k)| goes(&l, h, [EDGES[1] + 6_000 + 900 * k, -98_000]))
        .collect();
    l.at("stop_1");
    let seats: Vec<u64> = (hands.iter_mut().zip(&bodies))
        .map(|(h, b)| boards(&l, h, *b))
        .collect();
    let front = seats.iter().position(|s| *s == WHEEL);
    let front = front.expect("somebody in the front seat");
    l.between(3_000);
    drop(server);
    takes(
        &l,
        "open_bus",
        &std::fs::read_to_string(kinds().join(BUS)).unwrap(),
    );
    let (_server, _) = l.serve(&[]);
    for stop in ["stop_2", "stop_3"] {
        let said = l.at(stop);
        assert_eq!((said.alone, &said.fault), (None, &None), "driven at {stop}");
        for (body, seat) in bodies.iter().zip(&seats) {
            assert_eq!(l.seat(*body).1, Some(*seat), "in the same place");
        }
        l.between(1_000);
    }
    l.at("stop_4");
    let mut driver = again(&l, &hands[front]);
    let rose = alone(&mut driver, "eden:rise");
    assert_eq!(rose.kind, 1, "off at the stop: {rose:?}");
    let said = l.until("it stands", stands);
    assert_eq!(said.calls[said.at.unwrap()].stop, l.ids["stop_4"]);
}
