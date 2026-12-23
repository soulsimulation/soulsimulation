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

/// Soul 2 sets off, so whatever was judged with it standing is out of date.
fn passes_by(c: &mut Case) {
    let at = c.at(2);
    c.hands[2].walk_to(c.w.ground, Vec3::new(at.x, 0, at.z - 6 * M));
}

/// A crew whose load is on its way down after its first carrier went, somebody walking by.
fn half_gone(tag: &str, envs: &[(&str, &str)], go: impl FnOnce(&mut Case)) -> (Case, Id) {
    let mut c = Case::new(tag);
    restart_with(&mut c, envs);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(-4 * M, 8 * M));
    go(&mut c);
    going_down(&c, crew);
    passes_by(&mut c);
    (c, crew)
}

#[test]
fn i9493_the_last_carrier_retires_while_somebody_walks_by() {
    for [first, last] in [[0, 1], [1, 0]] {
        let (mut c, _) = half_gone("owed-retire", &[], |c| {
            c.hands[first].send_to("life:leave", None, BTreeMap::new());
            let got = socket_end(&mut c.hands[first].s);
            assert_eq!(got.kind, 1, "{got:?}");
        });
        c.hands[last].send_to("life:leave", None, BTreeMap::new());
        let got = socket_end(&mut c.hands[last].s);
        assert_eq!(got.kind, 1, "{got:?}");
        comes_down(&c, "crate", 5);
    }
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

/// Both clients are lost, the second a third of a second after the first.
fn both_lost(tag: &str) -> (Case, Id, UnixStream) {
    let mut socket = None;
    let (c, crew) = half_gone(tag, SOON, |c| {
        let mut s = connect_socket(&c.socket);
        here_are(c, &mut s, [true, true, true]);
        std::thread::sleep(Duration::from_millis(300));
        here_are(c, &mut s, [false, true, true]);
        std::thread::sleep(Duration::from_millis(500));
        here_are(c, &mut s, [false, false, true]);
        socket = Some(s);
    });
    (c, crew, socket.unwrap())
}

#[test]
fn i9493_the_last_client_is_lost_while_somebody_walks_by() {
    let (c, crew, _socket) = both_lost("owed-lost");
    let stood = [c.at(0), c.at(1)];
    comes_down(&c, "crate", 8);
    let end = Instant::now() + Duration::from_secs(20);
    while !members_of(&c.w, crew).is_empty() {
        assert!(Instant::now() < end, "the lost clients never left the crew");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!([c.at(0), c.at(1)], stood, "nobody was moved");
}

/// The world is killed while the last lost client's body still has the load.
#[test]
fn i9493_a_load_still_to_land_comes_down_after_a_restart() {
    let (mut c, _, _socket) = both_lost("owed-restart");
    std::thread::sleep(Duration::from_millis(500));
    restart_stranger(&mut c);
    comes_down(&c, "crate", 8);
}

/// Trial only: can a new crew take a load that hangs, or it goes on hanging?
#[test]
fn x9493_can_a_new_crew_take_a_load_that_hangs() {
    let (mut c, _, mut socket) = both_lost("hang-again");
    std::thread::sleep(Duration::from_secs(5));
    println!("HANG at {:?} on ground {:?}", where_is(&c.w, c.nodes["crate"]), c.w.ground);
    here_are(&c, &mut socket, [true, true, true]);
    std::thread::sleep(Duration::from_secs(1));
    let _ = socket_end(&mut c.hands[2].s);
    for round in 0..2 {
        println!("ROUND {round}: carriers {:?} {:?}", c.at(0), c.at(1));
        let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
        let got = c.hands[0].act("activity:offer", c.w.ground, BTreeMap::from([
            (1, pinned_activity(&c.w, "mars:carry_activity")),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(invited)),
        ]));
        println!("OFFER {} {} {}", got.kind, got.why, "");
        let crew = created_by(&c.w, &got.entries, "mars:carry_activity@");
        for i in 0..2 {
            let got = c.hands[1 - i].act("activity:accept", crew, BTreeMap::new());
            println!("ACCEPT {} {} {}", got.kind, got.why, "");
        }
        let got = c.hands[0].act("carry:lift", crew, BTreeMap::from([(1, c.nodes["crate"].to_value())]));
        println!("LIFT {} {} {} {}", got.kind, got.why, "", "");
        std::thread::sleep(Duration::from_secs(3));
        println!("AFTER LIFT {:?} crew {crew:?}", where_is(&c.w, c.nodes["crate"]));
        let got = c.hands[1].act("carry:set-down", crew, BTreeMap::new());
        println!("SET DOWN {} {} {}", got.kind, got.why, "");
        std::thread::sleep(Duration::from_secs(3));
        println!("AFTER SET DOWN {:?}", where_is(&c.w, c.nodes["crate"]));
        for i in 0..2 { let g = c.hands[i].act("activity:leave", crew, BTreeMap::new()); println!("LEAVE {} {}", g.kind, g.why); }
        restart_with(&mut c, &[]);
        std::thread::sleep(Duration::from_secs(2));
        println!("AFTER RESTART {:?}", where_is(&c.w, c.nodes["crate"]));
    }
}
