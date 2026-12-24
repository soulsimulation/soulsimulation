// #4932: a load let go that the walkers' map does not have yet, on the way of something that is driven.

/// The crate two retiring carriers let go lies on a bicycle's way, its map held back the whole time: the bicycle goes
/// round it and never through it.
#[test]
fn i4932_a_load_just_let_go_is_gone_round() {
    use replica::effects::{Body, Change};
    use replica::schedule::course::{Course, Table};
    use replica::schedule::F_COURSE;
    let (from, to) = (p(0, 20 * M), p(0, -8 * M));
    let mut c = Case::new_with("driven-let-go", |d, text| {
        let facts = with_boxes(d, text, &[("bicycle", from, [100, 850], 1000)]);
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/vehicles/bicycle.json");
        let text = std::fs::read_to_string(shipped).unwrap();
        let ours = text.replace("\"eden:bicycle\"", "\"test:bicycle\"");
        assert_ne!(ours, text);
        std::fs::write(d.join("entries/bicycle.json"), ours).unwrap();
        facts
    });
    restart_with(&mut c, &[("WORLDD_TEST_OWED_HELD", "1")]);
    let (bicycle, load) = (c.nodes["bicycle"], c.nodes["crate"]);
    c.crew("crate", p(0, 8 * M), &crate_entry());
    c.walk(2, Vec3::new(from.x - 2 * M, 0, from.z));
    let got = c.hands[2].act("eden:ride", bicycle, BTreeMap::new());
    assert_eq!(got.kind, 1, "on it: {got:?}");
    both_retire(&mut c, [0, 1]);
    let process = c.process.as_ref().unwrap();
    process.line("worldd: test-owed: the map of", 20);
    let (at, ax, _) = axes_of(&c.w, load);
    let there = Value::Array(vec![int(to.x), int(to.z)]);
    let got = c.hands[2].act("carrier:steer", bicycle, BTreeMap::from([(1, there)]));
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
    let begun = Instant::now();
    let mut on: Vec<(i64, Option<Table>)> = Vec::new();
    while !matches!(on.last(), Some((_, None))) {
        assert!(begun.elapsed() < Duration::from_secs(60), "it does not come there");
        std::thread::sleep(Duration::from_millis(500));
        on = Vec::new();
        for e in logged(&c.w).iter().flat_map(|p| &p.effects) {
            let Body::Changes(cs) = &e.body else { continue };
            for ch in cs {
                let Change::Set { node, field, to, .. } = &ch.change else { continue };
                if (*node, *field) == (bicycle, F_COURSE) {
                    on.push((e.envelope.at, Course::read(to).map(|c| c.load().unwrap())));
                }
            }
        }
    }
    // How far its middle is from the crate at every step, by the crate's own axis across.
    let end = on.last().unwrap().0;
    let mut near = i64::MAX;
    let mut last = Vec3::ZERO;
    for t in (on[0].0..end).step_by(50_000) {
        let (_, table) = on.iter().rev().find(|(at, _)| *at <= t).unwrap();
        let Some(table) = table else { continue };
        last = table.at(t).unwrap().0;
        let d = [last.x - at.x, last.z - at.z].map(i128::from);
        let (a, b) = (i128::from(ax.x), i128::from(ax.z));
        let across = ((d[0] * a + d[1] * b) / i128::from(M)) as i64;
        let along = ((d[1] * a - d[0] * b) / i128::from(M)) as i64;
        let (x, z) = ((across.abs() - 300_000).max(0), (along.abs() - M).max(0));
        near = near.min((x * x + z * z).isqrt());
    }
    println!("#4932 let go: its middle {near} um off the crate at the nearest");
    assert!(near >= 275_000, "through it: {near} um");
    assert!(near < 3 * M, "the crate was not on its way: {near} um");
    assert!(distance(last, to) < 300_000, "{last:?} for {to:?}");
}

/// A cart that two carry and one drives, let go a moment ago and on no map yet, is driven off by whoever gets on: it is
/// not in its own way. A bicycle stands by that is on no map yet either, so the world keeps count of such things.
#[test]
fn i4932_a_thing_just_let_go_is_driven_off_at_once() {
    let at = p(0, 20 * M);
    let mut c = Case::new_with("driven-cart", |d, text| {
        let facts = with_boxes(d, text, &[("bicycle", at, [100, 850], 1000)]);
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/vehicles/bicycle.json");
        let text = std::fs::read_to_string(shipped).unwrap();
        let ours = text.replace("\"eden:bicycle\"", "\"test:bicycle\"");
        std::fs::write(d.join("entries/bicycle.json"), ours).unwrap();
        let says = r#"{"slots":{"box":{"admits":"body","posture":"sit","most":1,"at_mm":[0,600,0],"stand":"side"}},
          "forms":{"ride":{"who":"anyone","starts":"act","needs":[{"need":"slot_free","slot":"box"}],
            "steps":[{"step":"walk_to","point":"box"},{"step":"sit","slot":"box"}],
            "effects":[{"change":"reparent","what":"actor","into":"box","event":"sat_down"}]},
           "steer":{"who":"holder","starts":"act",
            "takes":{"toward":{"type":"thing","select":{"of":"things","in":"here","anchor":"me","order":"nearest","rank":1}}},
            "needs":[],"steps":[{"step":"move","move":"steer","at":"middle","toward":{"arg":"toward"}}],"effects":[]}},
          "vehicle":{"drive":"box","steer":"steer","speed_mm_s":2000,"ground":"level"}}"#;
        let read = |text: &str| match json::parse(text).unwrap() {
            json::Value::Obj(of) => of,
            _ => panic!("an entry"),
        };
        let mut cart = read(&crate_entry().to_json());
        for (key, value) in &mut cart {
            if let ("points", json::Value::Obj(points)) = (key.as_str(), value) {
                let side = r#"{"role":"stand","at_mm":[800,0,0],"yaw_mdeg":-90000}"#;
                points.push(("side".into(), json::parse(side).unwrap()));
            }
        }
        cart.extend(read(says));
        let cart = json::Value::Obj(cart).to_json();
        std::fs::write(d.join("entries/crate.json"), cart).unwrap();
        facts
    });
    restart_with(&mut c, &[("WORLDD_TEST_OWED_HELD", "1")]);
    let (bicycle, cart) = (c.nodes["bicycle"], c.nodes["crate"]);
    let drive = |c: &mut Case, thing: Id, to: Vec3| {
        let got = c.hands[2].act("eden:ride", thing, BTreeMap::new());
        assert_eq!(got.kind, 1, "on it: {got:?}");
        let there = Value::Array(vec![int(to.x), int(to.z)]);
        let got = c.hands[2].act("carrier:steer", thing, BTreeMap::from([(1, there)]));
        assert_eq!(got.kind, 1, "off it goes: {got:?}");
        let me = body_of(&c.w, c.w.souls[2]);
        let begun = Instant::now();
        // Nobody gets off while it goes.
        while c.hands[2].act("eden:stand", me, BTreeMap::new()).kind != 1 {
            assert!(begun.elapsed() < Duration::from_secs(60), "it does not come there");
            std::thread::sleep(Duration::from_millis(500));
        }
        let (is, ..) = axes_of(&c.w, thing);
        assert!(distance(Vec3::new(is.x, 0, is.z), to) < 300_000, "{is:?} for {to:?}");
    };
    c.walk(2, Vec3::new(at.x - 2 * M, 0, at.z));
    drive(&mut c, bicycle, p(0, 15 * M));
    // One map is made at a time: while this one is held back, the cart's is not even asked for.
    let process = c.process.as_ref().unwrap();
    process.line("worldd: test-owed: the map of", 20);
    c.crew("crate", p(0, 8 * M), &crate_entry());
    c.walk(2, p(3 * M, 8 * M));
    both_retire(&mut c, [0, 1]);
    drive(&mut c, cart, p(0, -8 * M));
}
