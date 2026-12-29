// #9369: a load let go with nobody left to wait for its map is on the walkers' map soon after, as a restart has it.

/// Souls `order` leave the world one after the other, the second while the first one's landing is out to be judged.
fn both_retire(c: &mut Case, order: [usize; 2]) {
    c.hands[order[0]].send_to("life:leave", None, BTreeMap::new());
    let process = c.process.as_ref().unwrap();
    process.line("worldd: carry.landing-judged", 20);
    c.hands[order[1]].send_to("life:leave", None, BTreeMap::new());
    for i in order {
        let got = socket_end(&mut c.hands[i].s);
        assert_eq!(got.kind, 1, "Soul {i} leaves the world: {got:?}");
    }
}

/// The load is on the walkers' map, which is the one a start builds of the world as it is: what the world said of it.
fn mapped(c: &Case) -> String {
    let process = c.process.as_ref().unwrap();
    let same = process.line("worldd: test-map ", 30);
    assert!(same.contains(" differ=0 "), "live and restarted: {same}");
    assert!(!same.contains(" shut=0 "), "the load shuts ground: {same}");
    process.line("worldd: carry.map-installed", 5)
}

/// Soul 2 alone goes on after a restart: the carriers have left the world.
fn restart_stranger(c: &mut Case) {
    let sequence = c.hands[2].sequence;
    c.process.take();
    let process = serve_with(&c.w, &c.socket, None);
    process.line("listening ", 120);
    c.process = Some(process);
    c.hands[2] = Hand {
        sequence,
        ..Hand::new(&c.socket, &c.w, c.w.souls[2])
    };
    std::thread::sleep(Duration::from_millis(1300));
}

/// The nearest Soul 2's middle came to a load of half sizes `half` lying at `lies`, in the rows from part `first` on.
fn nearest(c: &Case, first: usize, half: [i64; 2], lies: (Vec3, Vec3, Vec3)) -> i64 {
    let body = body_of(&c.w, c.w.souls[2]);
    let mut near = i64::MAX;
    for part in logged(&c.w).iter().skip(first) {
        let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) else {
            continue;
        };
        for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
            if id == body {
                let (at, ax, az) = lies;
                let d = (pose.position.x - at.x, pose.position.z - at.z);
                let along = |a: Vec3| {
                    ((i128::from(d.0) * i128::from(a.x) + i128::from(d.1) * i128::from(a.z))
                        / i128::from(M)) as i64
                };
                let x = (along(ax).abs() - half[0]).max(0);
                let z = (along(az).abs() - half[1]).max(0);
                near = near.min((x * x + z * z).isqrt());
            }
        }
    }
    near
}

/// Soul 2 walks from one side of the load to the other and never through it, on the live map and after a restart,
/// which moves neither.
fn walks_round(c: &mut Case, load: &str, half: [i64; 2]) {
    let lies = axes_of(&c.w, c.nodes[load]);
    let (parent, slot, at) = where_is(&c.w, c.nodes[load]);
    assert_eq!((parent, slot), (Some(c.w.ground), None));
    let far = Vec3::new(at.x + 3 * M, 0, at.z);
    let near = Vec3::new(at.x - 3 * M, 0, at.z);
    let room = sim::ground::HUMAN_RADIUS * 1000 - 5_000;
    let first = logged(&c.w).len();
    c.walk(2, far);
    let came = nearest(c, first, half, lies);
    assert!(came >= room, "live: {came} um from the load");
    let stood = c.at(2);
    restart_stranger(c);
    assert_eq!(axes_of(&c.w, c.nodes[load]), lies, "the load lies as it lay");
    assert_eq!(c.at(2), stood, "nobody was moved");
    let first = logged(&c.w).len();
    c.walk(2, near);
    let came = nearest(c, first, half, lies);
    assert!(came >= room, "restarted: {came} um from the load");
}

#[test]
fn i9369_a_crate_two_retiring_carriers_let_go_is_walked_round_in_either_order() {
    for order in [[0, 1], [1, 0]] {
        let mut c = Case::new("map-owed");
        c.crew("crate", p(0, 8 * M), &crate_entry());
        c.carry(Vec3::new(4 * M, 0, 0));
        c.walk(2, p(M, 8 * M));
        both_retire(&mut c, order);
        mapped(&c);
        walks_round(&mut c, "crate", [300_000, M]);
    }
}

/// Another load, of another size and family.
#[test]
fn i9369_a_trunk_two_retiring_carriers_let_go_is_walked_round() {
    let entry = json::parse(
        r#"{
        "format":"souls-entry/1","kind":"test:trunk","owner":"thing",
        "points":{
            "a":{"role":"grip","at_mm":[0,250,-800]},
            "b":{"role":"grip","at_mm":[0,250,800]}
        },
        "geometry":{"bounds_mm":[400,500,1600],"solids_mm":[[0,0,200,800,0,0,500]]},
        "motion":{"how":"two_hands"},"loose":{"ever":true}
    }"#,
    )
    .unwrap();
    let at = p(-4 * M, 8 * M);
    let mut c = Case::new_with("map-owed-trunk", |d, text| {
        let facts = with_boxes(d, text, &[("trunk", at, [200, 800], 500)]);
        std::fs::write(d.join("entries/trunk.json"), entry.to_json()).unwrap();
        facts
    });
    c.crew("trunk", at, &entry);
    c.carry(Vec3::new(2 * M, 0, 0));
    c.walk(2, p(-4 * M, 8 * M));
    both_retire(&mut c, [0, 1]);
    mapped(&c);
    walks_round(&mut c, "trunk", [200_000, 800_000]);
}

/// The crate across the pen's only way out would shut the stranger in. Its map waits, named, and nobody is moved. The
/// stranger still gets out, and then the map is installed.
#[test]
fn i9369_a_map_that_would_shut_a_soul_in_waits_until_it_is_out() {
    for order in [[0, 1], [1, 0]] {
        let (mut c, _, at, inside) = pen("map-owed-pen");
        let stood = c.at(2);
        both_retire(&mut c, order);
        let said = c.process.as_ref().unwrap().line("worldd: carry.map-owed", 20);
        assert!(said.contains("edit.would-cut-off"), "why: {said}");
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(c.at(2), stood, "nobody was moved");
        c.walk(2, Vec3::new(at.x, 0, at.z));
        mapped(&c);
        let lies = axes_of(&c.w, c.nodes["crate"]);
        let first = logged(&c.w).len();
        let got = c.aim(2, inside);
        let came = nearest(&c, first, [300_000, M], lies);
        assert!(came >= sim::ground::HUMAN_RADIUS * 1000 - 5_000, "{got:?}: {came}");
    }
}

/// What was let go across the pen's only way out can be sat on: the stranger sits down on it, from inside. Its map
/// still waits, for getting up it would be shut in (#4932); once it is out the map goes in.
#[test]
fn i9369_a_map_that_would_shut_in_who_sits_on_the_load_waits_until_it_is_out() {
    let entry = json::parse(
        r#"{
        "format":"souls-entry/1","kind":"test:crate","owner":"thing",
        "points":{
            "left":{"role":"grip","at_mm":[0,300,-1000]},
            "right":{"role":"grip","at_mm":[0,300,1000]},
            "one_side":{"role":"stand","at_mm":[-650,0,0],"yaw_mdeg":90000},
            "other_side":{"role":"stand","at_mm":[650,0,0],"yaw_mdeg":270000}
        },
        "slots":{
            "one":{"admits":"body","posture":"sit","most":1,"at_mm":[-150,465,0],"stand":"one_side"},
            "other":{"admits":"body","posture":"sit","most":1,"at_mm":[150,465,0],"stand":"other_side"}
        },
        "geometry":{"bounds_mm":[600,600,2000],"solids_mm":[[0,0,300,1000,0,0,600]]},
        "forms":{"sit":{
            "who":"anyone","starts":"act",
            "takes":{"seat":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},
            "needs":[{"need":"slot_free","slot":{"arg":"seat"}}],
            "steps":[{"step":"walk_to","point":{"arg":"seat"}},{"step":"sit","slot":{"arg":"seat"}}],
            "effects":[{"change":"reparent","what":"actor","into":{"arg":"seat"},"event":"sat_down"}]
        }},
        "motion":{"how":"two_hands"},"loose":{"ever":true}
    }"#,
    )
    .unwrap();
    let written = entry.to_json();
    let (mut c, at, _) = pen_walls_with("map-owed-seat", &[], |d| {
        std::fs::write(d.join("entries/crate.json"), written).unwrap();
    });
    let load = c.nodes["crate"];
    c.crew("crate", at, &entry);
    c.carry(Vec3::new(4 * M, 0, 0));
    both_retire(&mut c, [0, 1]);
    let process = c.process.as_ref().unwrap();
    let said = process.line("worldd: carry.map-owed", 20);
    assert!(said.contains("edit.would-cut-off"), "why: {said}");
    c.hands[2].send("eden:sit", load, BTreeMap::new());
    let sat = socket_end(&mut c.hands[2].s);
    assert_eq!(sat.kind, 1, "it sits down on it: {}", sat.why);
    let body = body_of(&c.w, c.w.souls[2]);
    assert_eq!(where_is(&c.w, body).0, Some(load), "on it");
    std::thread::sleep(Duration::from_secs(3));
    let process = c.process.as_ref().unwrap();
    let said: Vec<String> = process.lines.try_iter().collect();
    assert!(
        !said.iter().any(|l| l.contains("carry.map-installed")),
        "its way out is shut while it sits: {said:#?}"
    );
    c.hands[2].send_to("eden:rise", None, BTreeMap::new());
    let rose = socket_end(&mut c.hands[2].s);
    assert_eq!(rose.kind, 1, "it gets up: {}", rose.why);
    c.walk(2, Vec3::new(at.x, 0, at.z));
    mapped(&c);
}

/// The world served again, before a lift, where a client gone 1.5 s has left its activities.
fn restart_gone_soon(c: &mut Case) {
    restart_with(c, &[("WORLDD_GONE_AFTER_MS", "1500")]);
}

fn restart_with(c: &mut Case, envs: &[(&str, &str)]) {
    let sequences: Vec<u64> = c.hands.iter().map(|h| h.sequence).collect();
    c.process.take();
    let process = serve_env(&c.w, &c.socket, None, envs);
    process.line("listening ", 120);
    c.process = Some(process);
    for (i, sequence) in sequences.into_iter().enumerate() {
        c.hands[i] = Hand {
            sequence,
            ..Hand::new(&c.socket, &c.w, c.w.souls[i])
        };
    }
}

/// Tells the world whose clients are here: Soul 2's, and the carriers' when `carriers`.
fn here(c: &Case, socket: &mut UnixStream, carriers: bool) {
    let rows: Vec<(String, bool)> = (c.w.souls.iter().enumerate())
        .map(|(i, s)| {
            let scope = replica::encode::to_hex(&s.scope().0);
            let grant = format!("soul-{scope}-{}", s.counter());
            (grant, carriers || i == 2)
        })
        .collect();
    let frame = worldd::away::frame(&rows, true);
    let long = u32::try_from(frame.len()).unwrap();
    socket.write_all(&long.to_be_bytes()).unwrap();
    socket.write_all(&frame).unwrap();
    std::thread::sleep(Duration::from_millis(300));
}

/// Waits until nobody is in crew `crew` and its crate lies on the ground: the last one goes once it is down (#9493).
fn all_let_go(c: &Case, crew: Id) {
    let end = Instant::now() + Duration::from_secs(10);
    while !members_of(&c.w, crew).is_empty()
        || where_is(&c.w, c.nodes["crate"]).0 != Some(c.w.ground)
    {
        assert!(Instant::now() < end, "somebody still holds it");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Both carriers' clients are gone in mid carry: the clock lets the load go at once, and their bodies
/// stay standing at its ends.
#[test]
fn i9369_a_crate_two_lost_clients_let_go_is_walked_round() {
    let mut c = Case::new("map-owed-gone");
    restart_gone_soon(&mut c);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 8 * M));
    let stood = [c.at(0), c.at(1)];
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    mapped(&c);
    all_let_go(&c, crew);
    assert_eq!([c.at(0), c.at(1)], stood, "nobody was moved");
    walks_round(&mut c, "crate", [300_000, M]);
    assert_eq!([c.at(0), c.at(1)], stood, "nor by the restart");
}

/// The load is taken up again while its map waits: what was owed for where it lay is dropped, never installed over the
/// opening it has left.
#[test]
fn i9369_a_load_taken_up_again_is_owed_no_map_where_it_lay() {
    let (mut c, at, inside) = pen_walls("map-owed-again", &[]);
    restart_gone_soon(&mut c);
    let first = c.crew("crate", at, &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    c.process.as_ref().unwrap().line("worldd: carry.map-owed", 20);
    all_let_go(&c, first);
    here(&c, &mut socket, true);
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    let again = c.lift_between("crate", invited, false);
    c.settle();
    c.carry(Vec3::new(-3 * M, 0, 0));
    assert_eq!(c.set_down(again).kind, 1);
    std::thread::sleep(Duration::from_secs(3));
    let process = c.process.as_ref().unwrap();
    let late = process.lines.try_iter().find(|l| l.contains("carry.map-installed"));
    assert_eq!(late, None, "a map of where it lay");
    c.walk(2, Vec3::new(at.x + 2 * M, 0, at.z));
    c.walk(2, inside);
}

/// An ordinary set-down whose landing is written with no prepared map (`GenericLanding` with a holder inside its
/// footprint): it is owed its map like any release, and the map is not installed twice.
#[test]
fn i9369_an_ordinary_landing_written_without_its_map_gets_it() {
    let mut c = Case::new("map-owed-landing");
    restart_with(&mut c, &[("WORLDD_TEST_UNMAPPED_LANDING", "1")]);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 8 * M));
    assert_eq!(c.set_down(crew).kind, 1);
    mapped(&c);
    std::thread::sleep(Duration::from_secs(1));
    let process = c.process.as_ref().unwrap();
    let again = process.lines.try_iter().find(|l| l.contains("carry.map-installed"));
    assert_eq!(again, None);
    // The health file says it, once written again: one map asked for at a time, and none still owed.
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let text = std::fs::read_to_string(c.w.dir.join("health.json")).unwrap_or_default();
        let gauge = text.split_once("\"owed_maps\":").map_or("", |(_, o)| o);
        if gauge.starts_with("{\"limit\":1,\"loads\":0,\"out\":0,")
            && gauge.contains("\"installed\":1,")
        {
            break;
        }
        let gauge = gauge.split('}').next();
        assert!(Instant::now() < end, "owed_maps: {gauge:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The map that waits is not prepared again while neither the Soul in its way nor the ground changes.
#[test]
fn i9369_a_map_that_waits_is_not_prepared_again_until_something_changes() {
    let (mut c, _, at, _) = pen("map-owed-still");
    both_retire(&mut c, [0, 1]);
    let process = c.process.as_ref().unwrap();
    process.line("worldd: carry.map-owed", 20);
    process.lines.try_iter().for_each(drop);
    std::thread::sleep(Duration::from_secs(6));
    let asked = |c: &Case| {
        let lines = c.process.as_ref().unwrap().lines.try_iter();
        lines.filter(|l| l.starts_with("worldd: test-owed")).count()
    };
    assert_eq!(asked(&c), 0, "asked with nothing changed");
    c.walk(2, Vec3::new(at.x, 0, at.z));
    mapped(&c);
}

/// A Soul that walks to and fro beside the load does not keep its map out: the map is cut once and the Soul placed on it
/// again from where it is. Cutting takes 2 s here, about 3 m of its walk, so whole it is stale each time it comes back.
#[test]
fn i9369_a_map_goes_in_while_somebody_walks_beside_the_load() {
    let mut c = Case::new("map-owed-walked");
    restart_with(&mut c, &[("WORLDD_TEST_OWED_SLOW_MS", "2000")]);
    c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let ends = [p(M, 11 * M), p(7 * M, 11 * M)];
    c.walk(2, ends[0]);
    c.hands[0].send_to("life:leave", None, BTreeMap::new());
    let process = c.process.as_ref().unwrap();
    process.line("worldd: carry.landing-judged", 20);
    c.hands[1].send_to("life:leave", None, BTreeMap::new());
    for leg in 1..=5 {
        c.walk(2, ends[leg % 2]);
    }
    let said = mapped(&c);
    assert!(number(&said, "placed again: ") >= 1, "{said}");
    assert!(!said.contains("edit.body-stale"), "nobody came or went: {said}");
    let waited = number(&said, ", after ");
    assert!(waited <= 5_000, "it waited for the Soul to stand: {said}");
    walks_round(&mut c, "crate", [300_000, M]);
}

/// The number after `before` in what the world said.
fn number(said: &str, before: &str) -> u64 {
    let (_, rest) = said.split_once(before).expect(before);
    let end = rest.find(|ch: char| !ch.is_ascii_digit()).unwrap();
    rest[..end].parse().unwrap()
}

/// A Soul gone from beside the load while its map is cut: only the bodies there are placed again on that map (#10418), and
/// it is not cut anew, which could go on as long as somebody comes or goes each time.
#[test]
fn i9369_a_map_is_not_cut_again_when_somebody_leaves_meanwhile() {
    let mut c = Case::new("map-owed-left");
    restart_with(&mut c, &[("WORLDD_TEST_OWED_SLOW_MS", "2000")]);
    c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 11 * M));
    both_retire(&mut c, [0, 1]);
    std::thread::sleep(Duration::from_secs(1));
    c.hands[2].send_to("life:leave", None, BTreeMap::new());
    assert_eq!(socket_end(&mut c.hands[2].s).kind, 1);
    let said = mapped(&c);
    assert!(said.contains("refused before: never"), "{said}");
    assert!(number(&said, "placed again: ") >= 1, "{said}");
    assert!(number(&said, ", after ") <= 4_000, "{said}");
}

/// The answer is held back until the very tick a crew takes the load up again (`WORLDD_TEST_OWED_HELD`).
#[test]
fn i9369_a_load_taken_up_in_the_tick_its_map_comes_back_gets_none_where_it_lay() {
    let mut c = Case::new("map-owed-tick");
    let held = [
        ("WORLDD_GONE_AFTER_MS", "1500"),
        ("WORLDD_TEST_OWED_HELD", "1"),
    ];
    restart_with(&mut c, &held);
    let first = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    c.walk(2, p(M, 8 * M));
    let mut socket = connect_socket(&c.socket);
    here(&c, &mut socket, true);
    here(&c, &mut socket, false);
    c.process.as_ref().unwrap().line("worldd: test-owed: the map of", 30);
    all_let_go(&c, first);
    let lay = axes_of(&c.w, c.nodes["crate"]);
    here(&c, &mut socket, true);
    let invited = vec![body_of(&c.w, c.w.souls[1]).to_value()];
    c.lift_between("crate", invited, false);
    c.settle();
    c.carry(Vec3::new(3 * M, 0, 0));
    let process = c.process.as_ref().unwrap();
    let lines: Vec<String> = process.lines.try_iter().collect();
    let said = |what: &str| lines.iter().any(|l| l.contains(what));
    assert!(said("is let go of"), "the answer came in the lift's tick: {lines:?}");
    assert!(!said("carry.map-installed"), "a map of where it lay");
    let first = logged(&c.w).len();
    c.walk(2, Vec3::new(lay.0.x + 1_500_000, 0, lay.0.z));
    let came = nearest(&c, first, [0, 0], lay);
    assert!(came < 50_000, "went round where nothing lies: {came} um");
}

/// #9568: a crew's lift and its set-down leave the checker's own town as they leave the walkers', by the ground prepared
/// for them: that town is not built whole again, which on a large world holds every check behind it for seconds, and
/// after the lift and after the landing it has the very ground a town built whole from the world has.
#[test]
fn i9568_a_crews_lift_and_set_down_leave_the_checkers_town_as_a_whole_build_would() {
    let mut c = Case::new("crew-map-kept");
    let looks = [("WORLDD_TEST_OWN_TOWN", "1"), ("WORLDD_TOWN_COMPARE_S", "1")];
    restart_with(&mut c, &looks);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    // The thread takes a part in while it idles.
    let idle = || std::thread::sleep(Duration::from_secs(4));
    let mut lines: Vec<String> = Vec::new();
    for landing in [false, true] {
        if landing {
            c.carry(Vec3::new(4 * M, 0, 0));
            assert_eq!(c.set_down(crew).kind, 1);
        }
        idle();
        let process = c.process.as_ref().unwrap();
        let mut new: Vec<String> = process.lines.try_iter().collect();
        // On a busy machine the look waits for a copy that holds the edit, and comes later.
        while !new.iter().any(|l| l.starts_with("worldd: test-own-town: ")) {
            let line = process.lines.recv_timeout(Duration::from_secs(60));
            let line = line.unwrap_or_else(|_| panic!("compared (landing {landing}): {new:?}"));
            new.push(line);
        }
        let own: Vec<&String> = new
            .iter()
            .filter(|l| l.starts_with("worldd: test-own-town: "))
            .collect();
        assert!(
            own.iter().all(|l| l.ends_with(" classes that differ=0")),
            "as a whole build has it (landing {landing}): {own:?}"
        );
        lines.extend(new);
    }
    // The look a running world takes now and then found the same, on its own thread (#10130).
    let end = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let health = std::fs::read_to_string(c.w.dir.join("health.json")).unwrap_or_default();
        let count = health.split_once("\"compared\":{\"count\":").map(|(_, n)| n);
        if let Some(count) = count.filter(|n| !n.starts_with("0,")) {
            assert!(count.contains(",\"differ\":0,"), "{count:.60}");
            break;
        }
        assert!(std::time::Instant::now() < end, "compared: {health}");
        std::thread::sleep(Duration::from_millis(200));
    }
    lines.extend(c.process.as_ref().unwrap().lines.try_iter());
    assert!(!lines.iter().any(|l| l.contains("edit-check.town-differs")), "{lines:?}");
    lines.retain(|l| l.contains("edit-check.ground-whole"));
    assert!(
        lines.is_empty(),
        "the checker's town was built whole: {lines:?}"
    );
}
