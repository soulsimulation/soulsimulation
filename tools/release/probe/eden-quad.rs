
/// Trial only (#8061): twelve Souls born round a place of one Eden, the last two of the standard height and the others
/// 1.9 m, each told to climb the barn's ladder: half of them in the release look's order, a walk to the fountain first.
#[test]
#[ignore = "trial"]
fn trial_8061_many() {
    let facts = facts_path();
    let text = std::fs::read_to_string(&facts).unwrap();
    let im = import_eden::load(&text).expect("Eden loads");
    let scope = im.nodes["world"].scope();
    let table = im.nodes[facts_id(&text, "barn-craft-table").as_str()];
    let fountain = im.nodes[facts_id(&text, "campus-quad-fountain").as_str()];
    for at in ["-12,-97"] {
        let (served, dir, _) = {
            let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
            seed_and_serve(&facts, &format!("{root}/content/kinds"), &[], at, "t8061", &[])
        };
        let threads: Vec<_> = (0..12u64)
            .map(|k| {
                std::thread::sleep(Duration::from_millis(1500));
                let mut soul = join(&dir, 2 + k, scope);
                std::thread::spawn(move || {
                    let height = if k >= 10 { "1.75 m" } else { "1.9 m" };
                    soul.0
                        .set_read_timeout(Some(Duration::from_secs(230)))
                        .unwrap();
                    if k < 10 {
                        let look = BTreeMap::from([(1, Value::Bytes(br#"{"height":1.9}"#.to_vec()))]);
                        soul.act("life:look", None, look).expect("the look");
                    }
                    let fountain_first = k % 2 == 0 && at.starts_with("-12");
                    if fountain_first {
                        soul.send("eden:walk", Some(fountain), BTreeMap::new(), 120_000_000);
                        std::thread::sleep(Duration::from_secs(3));
                    }
                    let t0 = std::time::Instant::now();
                    soul.send("eden:walk", Some(table), BTreeMap::new(), 200_000_000);
                    if fountain_first {
                        let walked = soul.answer_said("eden:walk");
                        println!("SOUL {k} walk: {walked:?} {:.1} s", t0.elapsed().as_secs_f64());
                    }
                    let climbed = soul.answer_said("eden:walk");
                    println!("SOUL {k} {height} fountain first {fountain_first}: {climbed:?} after {:.1} s", t0.elapsed().as_secs_f64());
                })
            })
            .collect();
        for t in threads {
            println!("SOUL thread ended well: {}", t.join().is_ok());
        }
        std::thread::sleep(Duration::from_secs(1));
        let bytes = std::fs::read(dir.join("log")).unwrap();
        let mut ways: BTreeMap<Id, Vec<(Id, i64, i64)>> = BTreeMap::new();
        for r in sim::log::recover(&bytes).unwrap().records {
            if sim::recorder::is_input(&r) {
                continue;
            }
            let Ok(Value::Map(m)) = decode(&r).map(|d| d.value) else {
                continue;
            };
            if let Some(Value::Array(rows)) = m.get(&answers::BODIES) {
                for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    ways.entry(id).or_default().push((
                        pose.frame.node,
                        pose.position.x / 1000,
                        pose.position.z / 1000,
                    ));
                }
            }
        }
        for (n, way) in ways.values().enumerate() {
            println!("BODY {n} of {at}: from {:?} to {:?}", &way[0], &way[way.len() - 1]);
        }
        drop(served);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
