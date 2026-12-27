// #11174: a lift that somebody holds up ends when its crew asks.

/// Souls 0 and 1 take up the crate, which lies a quarter of a metre beside them, so it is drawn in to them as it goes up.
/// Soul 2 stands there and does not move. Returned once the world says that the lift waits, and, when it `presses` on,
/// once Soul 2 has come as near to the crate as it gets: then it stands where the crate would come straight down.
fn held_up(tag: &str, presses: bool) -> (Case, Id) {
    let mut c = Case::setup_souls(tag, |_, text| text, 5, &[], &[]);
    let at = p(0, 8 * M);
    let [back, front] = sim::activity::carry::Load::of(&crate_entry())
        .unwrap()
        .places();
    for (i, z) in [(0, front), (1, back)] {
        c.walk(i, Vec3::new(at.x + 2 * M, 0, at.z + z));
        c.walk(i, Vec3::new(at.x + M / 4, 0, at.z + z));
    }
    let to = Vec3::new(at.x + 600_000, 0, at.z);
    c.walk(2, Vec3::new(at.x + 2 * M, 0, at.z));
    c.aim(2, to);
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    let crew = c.lift_between("crate", invited, false);
    let waits = Value::Text(Name::new("souls:lift-waiting").unwrap());
    let end = Instant::now() + Duration::from_secs(10);
    while !logged(&c.w)
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
        .any(|e| e.fields.get(&1) == Some(&crew.to_value()) && e.fields.get(&3) == Some(&waits))
    {
        assert!(Instant::now() < end, "Soul 2 holds the lift up");
        std::thread::sleep(Duration::from_millis(100));
    }
    if presses {
        c.aim(2, Vec3::new(at.x + 300_000, 0, at.z));
    }
    (c, crew)
}

/// The crate comes down on nobody, and Soul 2 stands where it `stood`. Where it lies.
fn lies_clear(c: &Case, stood: Vec3) -> Vec3 {
    let end = Instant::now() + Duration::from_secs(20);
    let rest = loop {
        let (parent, _, at) = where_is(&c.w, c.nodes["crate"]);
        if parent == Some(c.w.ground) {
            break at;
        }
        assert!(Instant::now() < end, "the crate never came down");
        std::thread::sleep(Duration::from_millis(50));
    };
    for hand in 0..3 {
        assert!(!under(c.at(hand), rest), "on Soul {hand}: {rest:?}");
    }
    assert_eq!(c.at(2), stood, "nobody moved Soul 2");
    rest
}

/// Souls 0 and 1 walk off, and two others take the crate up from where it lies and carry it away.
fn others_carry_it(c: &mut Case, rest: Vec3) {
    for (hand, z) in [(0, 4 * M), (1, 12 * M)] {
        c.walk(hand, p(6 * M, z));
    }
    for (a, b) in [(0, 3), (1, 4)] {
        c.hands.swap(a, b);
        c.w.souls.swap(a, b);
    }
    c.crew("crate", rest, &crate_entry());
    c.carry(Vec3::new(-2 * M, 0, 0));
}

/// #11174: a lift that somebody holds up ends when one of its crew asks to set the load down, however long they stand
/// there. Before, the set-down waited for them.
#[test]
fn a_lift_somebody_holds_up_is_set_down_when_its_crew_asks() {
    let mut refused = Vec::new();
    for (presses, secs) in [(false, 62), (false, 6), (true, 6)] {
        let (mut c, crew) = held_up("held-up-down", presses);
        std::thread::sleep(Duration::from_secs(secs));
        let stood = c.at(2);
        assert_eq!(where_is(&c.w, c.nodes["crate"]).0, Some(crew));
        let got = c.hands[0].act("carry:set-down", crew, BTreeMap::new());
        if got.kind != 1 {
            refused.push((presses, secs, got));
            continue;
        }
        let rest = lies_clear(&c, stood);
        for hand in [1, 0] {
            let got = c.hands[hand].act("activity:leave", crew, BTreeMap::new());
            assert_eq!(got.kind, 1, "{presses}, {secs} s: Soul {hand} leaves: {got:?}");
        }
        others_carry_it(&mut c, rest);
    }
    assert!(refused.is_empty(), "Soul 2 presses on, after how long: {refused:?}");
}

/// #11174: one of them leaves such a lift, wherever Soul 2 stands, and whether the other asks nothing or asks to go on with
/// it: the one is free, the crate lies. Before, nobody could leave it while Soul 2 stood where it comes straight down.
#[test]
fn one_leaves_a_lift_somebody_holds_up_whatever_the_other_asks() {
    let mut refused = Vec::new();
    for (presses, goes_on) in [(true, false), (true, true), (false, true)] {
        let (mut c, crew) = held_up("held-up-leave", presses);
        std::thread::sleep(Duration::from_secs(6));
        let stood = c.at(2);
        let load = BTreeMap::from([(1, c.nodes["crate"].to_value())]);
        let asked = Instant::now();
        c.hands[1].send("activity:leave", crew, BTreeMap::new());
        if goes_on {
            c.hands[0].send("carry:lift", crew, load);
        }
        let got = socket_end(&mut c.hands[1].s);
        let after = asked.elapsed();
        if got.kind != 1 || after >= Duration::from_secs(20) {
            refused.push((presses, goes_on, after, got));
            continue;
        }
        if goes_on {
            socket_end(&mut c.hands[0].s);
        }
        let rest = lies_clear(&c, stood);
        let got = c.hands[0].act("activity:leave", crew, BTreeMap::new());
        assert_eq!(got.kind, 1, "{presses}, {goes_on}: Soul 0 leaves: {got:?}");
        others_carry_it(&mut c, rest);
    }
    assert!(refused.is_empty(), "Soul 2 presses on, the other goes on: {refused:?}");
}

/// PROBE: Soul 2 stands at 600 or walks up as they lift, then asks to walk on to `on`; then a set-down or a leave is asked.
fn probe_pressed(tag: &str, later: bool, on: Option<i64>, verb: &str) {
    let mut c = Case::setup_souls(tag, |_, text| text, 5, &[], &[]);
    let at = p(0, 8 * M);
    let [back, front] = sim::activity::carry::Load::of(&crate_entry()).unwrap().places();
    for (i, z) in [(0, front), (1, back)] {
        c.walk(i, Vec3::new(at.x + 2 * M, 0, at.z + z));
        c.walk(i, Vec3::new(at.x + M / 4, 0, at.z + z));
    }
    let to = Vec3::new(at.x + 600_000, 0, at.z);
    c.walk(2, Vec3::new(at.x + 2 * M, 0, at.z));
    if !later {
        c.aim(2, to);
    }
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    let crew = c.lift_between("crate", invited, false);
    if later {
        c.hands[2].walk_to(c.w.ground, to);
    }
    std::thread::sleep(Duration::from_secs(6));
    let say = |c: &Case, when: &str| {
        let mm = |v: Vec3| ((v.x - at.x) / 1000, v.y / 1000, (v.z - at.z) / 1000);
        let events: Vec<_> = logged(&c.w)
            .iter()
            .flat_map(|p| &p.effects)
            .flat_map(|e| e.events.iter().flatten())
            .filter(|e| e.fields.get(&1) == Some(&crew.to_value()))
            .filter_map(|e| match e.fields.get(&3) {
                Some(Value::Text(n)) => Some(n.as_str().to_owned()),
                _ => None,
            })
            .collect();
        let crate_at = mm(where_is(&c.w, crew).2);
        let soul = mm(c.at(2));
        println!("PROBE {tag} {when}: crew's load over {crate_at:?}, Soul 2 at {soul:?}, gap {}, said {events:?}", soul.0 - crate_at.0);
    };
    say(&c, "waits");
    if let Some(on) = on {
        let began = Instant::now();
        let got = c.aim(2, Vec3::new(at.x + on, 0, at.z));
        println!("PROBE {tag} walks on: {} {} after {:?}", got.kind, got.why, began.elapsed());
        say(&c, "pressed");
    }
    let asked = Instant::now();
    let got = c.hands[1].act(verb, crew, BTreeMap::new());
    println!("PROBE {tag} {verb} after {:?}: {} {}", asked.elapsed(), got.kind, got.why);
}

#[test]
fn probe_stands_leave() {
    probe_pressed("stands-leave", false, None, "activity:leave");
}

#[test]
fn probe_on_500_leave() {
    probe_pressed("on-500-leave", false, Some(500_000), "activity:leave");
}

#[test]
fn probe_on_300_leave() {
    probe_pressed("on-300-leave", false, Some(300_000), "activity:leave");
}

#[test]
fn probe_on_0_leave() {
    probe_pressed("on-0-leave", false, Some(0), "activity:leave");
}

#[test]
fn probe_on_300_set_down() {
    probe_pressed("on-300-set-down", false, Some(300_000), "carry:set-down");
}

#[test]
fn probe_up_leave() {
    probe_pressed("up-leave", true, None, "activity:leave");
}

#[test]
fn probe_up_set_down() {
    probe_pressed("up-set-down", true, None, "carry:set-down");
}
