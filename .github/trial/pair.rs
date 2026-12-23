// Trial only: L6's scene.

/// A pair with a 2x4 up on Eden's open lawn, walked 3 m, and both ask to leave at once; the one who is out at once goes on
/// standing where she held it. 50 Souls in all, those left over standing about.
#[test]
#[ignore = "trial"]
fn l20_pair_leaves_a_joist_up() {
    let n: usize = std::env::var("TRIAL_N").unwrap().parse().unwrap();
    let souls = 50usize.max(2 * n);
    let spots = many_spots(30);
    let d = scratch("pair");
    let entries = d.join("entries");
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let copied = Command::new("cp").arg("-r").arg(&kinds).arg(&entries).status();
    assert!(copied.unwrap().success());
    let entry = std::fs::read_to_string(kinds.join("construction/two_by_four.json")).unwrap();
    let entry = json::parse(&entry).unwrap();
    let mut f = json::parse(&std::fs::read_to_string(std::env::var("TRIAL_FACTS").unwrap()).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        if let ("kinds", json::Value::Arr(a)) = (key.as_str(), &mut *value) {
            let hash = replica::encode::to_hex(&replica::ids::sha256(b"two_by_four@1"));
            a.push(
                json::parse(&format!(
                    r#"{{"ref":"two_by_four@1","hash":"{hash}","name":"mars:two_by_four","form":"point"}}"#
                ))
                .unwrap(),
            );
        }
        if let ("things", json::Value::Arr(a)) = (key.as_str(), value) {
            for (i, at) in spots.iter().take(n).enumerate() {
                a.push(many_thing(&format!("joist{i}"), "two_by_four", *at, [914, 19], 89));
            }
        }
    }
    let text = f.to_json();
    let nodes: BTreeMap<String, Id> = import_eden::load(&text).unwrap().nodes.into_iter().collect();
    let w = seed_entries(&d, &text, souls as u64, (0, 0), Some(&entries));
    let [back, front] = sim::activity::carry::Load::of(&entry).unwrap().places();
    let file = w.dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    let (_, json::Value::Arr(rows)) = top.iter_mut().find(|(k, _)| k == "souls").unwrap() else {
        panic!("souls")
    };
    for (i, row) in rows.iter_mut().enumerate() {
        let end = (if i % 2 == 0 { front } else { back }) / 1000;
        let [x, z] = spots[(i / 2) % 30];
        let json::Value::Arr(r) = row else {
            panic!("a row")
        };
        r[1] = json::Value::Int(i128::from(x + end + 600 * end.signum()));
        r[2] = json::Value::Int(i128::from(z));
    }
    std::fs::write(&file, meta.to_json()).unwrap();
    let socket = world_child::socket_dir(&d.file_name().unwrap().to_string_lossy()).join("s");
    let process = serve_env(&w, &socket, None, &[]);
    process.line("listening ", 600);
    let mut hands = many_hands(&w, &socket);
    many_born(&w, &mut hands, &|i| {
        let [x, z] = spots[(i / 2) % 30];
        let end = if i % 2 == 0 { front } else { back };
        Vec3::new(x * 1000 + end, 0, z * 1000)
    });
    std::thread::sleep(Duration::from_secs(5));
    many_mark("idle", 12);
    many_mark("lifting", 0);
    let bodies = many_bodies(&w);
    let pin = pinned_activity(&w, "mars:carry_activity");
    let mut offered = Vec::new();
    for i in 0..n {
        let got = hands[2 * i].act(
            "activity:offer",
            w.ground,
            BTreeMap::from([
                (1, pin.clone()),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(vec![bodies[2 * i + 1].to_value()])),
            ]),
        );
        assert_eq!(got.kind, 1, "offer {i}: {got:?}");
        offered.push(got.entries);
    }
    let crews = many_made(&w, &offered);
    for i in 0..n {
        let got = hands[2 * i + 1].act("activity:accept", crews[i], BTreeMap::new());
        assert_eq!(got.kind, 1, "accept {i}: {got:?}");
        let load = nodes[&format!("joist{i}")].to_value();
        let got = hands[2 * i].act("carry:lift", crews[i], BTreeMap::from([(1, load)]));
        assert_eq!(got.kind, 1, "lift {i}: {got:?}");
    }
    many_mark("walking", 3);
    for i in 0..n {
        let [x, z] = spots[i];
        hands[2 * i].walk_to(w.ground, Vec3::new(x * 1000 + front, 0, (z + 3_000) * 1000));
    }
    for i in 0..n {
        let got = socket_end(&mut hands[2 * i].s);
        assert_eq!(got.kind, 1, "walk {i}: {got:?}");
    }
    many_mark("held", 12);
    many_mark("both leave", 0);
    for i in 0..n {
        for side in 0..2 {
            hands[2 * i + side].send("activity:leave", crews[i], BTreeMap::new());
        }
    }
    // For each pair: who is out at once, and who waits.
    let mut waits: Vec<(usize, usize)> = Vec::new();
    for i in 0..n {
        let got = [0, 1].map(|side| heard(&mut hands[2 * i + side], 4).map(|g| g.kind));
        eprintln!("TRIAL pair {i}: the first answers {got:?}");
        match got {
            [Some(1), Some(3)] => waits.push((2 * i, 2 * i + 1)),
            [Some(3), Some(1)] => waits.push((2 * i + 1, 2 * i)),
            _ => {}
        }
    }
    eprintln!("TRIAL {} of {n} loads hang with one who left beside them", waits.len());
    many_mark("one stands beside", 45);
    many_mark("they walk off", 0);
    let from = Instant::now();
    for (gone, _) in &waits {
        let [x, z] = spots[gone / 2];
        let out = if gone % 2 == 0 { front + 1_500_000 } else { back - 1_500_000 };
        hands[*gone].walk_to(w.ground, Vec3::new(x * 1000 + out, 0, (z + 3_000) * 1000));
    }
    for (gone, stays) in &waits {
        let got = socket_end(&mut hands[*stays].s);
        let ms = from.elapsed().as_millis();
        let walk = socket_end(&mut hands[*gone].s);
        eprintln!(
            "TRIAL Soul {stays}'s leave ends {ms} ms after Soul {gone} set off: {} {}; that walk {} {} by {} ms",
            got.kind,
            got.why,
            walk.kind,
            walk.why,
            from.elapsed().as_millis()
        );
    }
    many_mark("all down", 12);
    eprintln!("TRIAL mark end");
    drop(process);
    let _ = std::fs::remove_dir_all(&d);
}
