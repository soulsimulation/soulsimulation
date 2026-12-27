// #11174: a lift that somebody holds up ends when its crew asks.

/// Right beside the crate, µm from its middle: the lift stops as it begins, and straight below it is clear.
const BESIDE: i64 = 600_000;
/// Further along its way in to its carriers: the crate has come part of that way, and straight below it they stand.
const ON_ITS_WAY: i64 = 850_000;

/// Souls 0 and 1 take up the crate, which lies a quarter of a metre beside them, so it is drawn in to them as it goes up.
/// Soul 2 stands `off` beside where it lay and does not move. Returned once the world says that the lift waits.
fn held_up(tag: &str, off: i64) -> (Case, Id) {
    let mut c = Case::setup_souls(tag, |_, text| text, 5, &[], &[]);
    let at = p(0, 8 * M);
    let [back, front] = sim::activity::carry::Load::of(&crate_entry())
        .unwrap()
        .places();
    for (i, z) in [(0, front), (1, back)] {
        c.walk(i, Vec3::new(at.x + 2 * M, 0, at.z + z));
        c.walk(i, Vec3::new(at.x + M / 4, 0, at.z + z));
    }
    let to = Vec3::new(at.x + off, 0, at.z);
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
    for (off, secs) in [(BESIDE, 62), (BESIDE, 6), (ON_ITS_WAY, 6)] {
        let (mut c, crew) = held_up("held-up-down", off);
        std::thread::sleep(Duration::from_secs(secs));
        let stood = c.at(2);
        assert_eq!(where_is(&c.w, c.nodes["crate"]).0, Some(crew));
        let got = c.hands[0].act("carry:set-down", crew, BTreeMap::new());
        if got.kind != 1 {
            refused.push((off, secs, got));
            continue;
        }
        let rest = lies_clear(&c, stood);
        for hand in [1, 0] {
            let got = c.hands[hand].act("activity:leave", crew, BTreeMap::new());
            assert_eq!(got.kind, 1, "{off}, {secs} s: Soul {hand} leaves: {got:?}");
        }
        others_carry_it(&mut c, rest);
    }
    assert!(refused.is_empty(), "how far off, after how long: {refused:?}");
}

/// #11174: one of them leaves such a lift, wherever Soul 2 stands, and whether the other asks nothing or asks to go on with
/// it: the one is free, the crate lies. Before, nobody could leave it while Soul 2 stood straight below the crate.
#[test]
fn one_leaves_a_lift_somebody_holds_up_whatever_the_other_asks() {
    let mut refused = Vec::new();
    for (off, goes_on) in [(ON_ITS_WAY, false), (ON_ITS_WAY, true), (BESIDE, true)] {
        let (mut c, crew) = held_up("held-up-leave", off);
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
            refused.push((off, goes_on, after, got));
            continue;
        }
        if goes_on {
            socket_end(&mut c.hands[0].s);
        }
        let rest = lies_clear(&c, stood);
        let got = c.hands[0].act("activity:leave", crew, BTreeMap::new());
        assert_eq!(got.kind, 1, "{off}, {goes_on}: Soul 0 leaves: {got:?}");
        others_carry_it(&mut c, rest);
    }
    assert!(refused.is_empty(), "how far off, the other goes on: {refused:?}");
}

/// PROBE: Soul 2 stands `off`, or walks up as they lift (`later`); one leaves after `secs`.
fn probe_leave_at(tag: &str, off: i64, later: bool, secs: u64) {
    let mut c = Case::setup_souls(tag, |_, text| text, 5, &[], &[]);
    let at = p(0, 8 * M);
    let [back, front] = sim::activity::carry::Load::of(&crate_entry()).unwrap().places();
    for (i, z) in [(0, front), (1, back)] {
        c.walk(i, Vec3::new(at.x + 2 * M, 0, at.z + z));
        c.walk(i, Vec3::new(at.x + M / 4, 0, at.z + z));
    }
    let to = Vec3::new(at.x + off, 0, at.z);
    c.walk(2, Vec3::new(at.x + 2 * M, 0, at.z));
    if !later {
        c.aim(2, to);
    }
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    let crew = c.lift_between("crate", invited, false);
    if later {
        c.hands[2].walk_to(c.w.ground, to);
    }
    std::thread::sleep(Duration::from_secs(secs));
    let mm = |v: Vec3| ((v.x - at.x) / 1000, v.y / 1000, (v.z - at.z) / 1000);
    let (on, _, crate_at) = where_is(&c.w, c.nodes["crate"]);
    let feet: Vec<_> = (0..3).map(|k| mm(c.at(k))).collect();
    println!("PROBE {tag}: held {} at {:?}, feet {feet:?}", on == Some(crew), mm(crate_at));
    let asked = Instant::now();
    c.hands[1].send("activity:leave", crew, BTreeMap::new());
    let got = socket_end(&mut c.hands[1].s);
    println!("PROBE {tag}: leave after {:?}: {} {}", asked.elapsed(), got.kind, got.why);
}

#[test]
fn probe_at_700() {
    probe_leave_at("at-700", 700_000, false, 6);
}

#[test]
fn probe_at_780() {
    probe_leave_at("at-780", 780_000, false, 6);
}

#[test]
fn probe_at_850() {
    probe_leave_at("at-850", 850_000, false, 6);
}

#[test]
fn probe_at_920() {
    probe_leave_at("at-920", 920_000, false, 6);
}

#[test]
fn probe_walks_up() {
    probe_leave_at("walks-up", 600_000, true, 6);
}

#[test]
fn probe_at_600_a_minute() {
    probe_leave_at("at-600-a-minute", 600_000, false, 62);
}
