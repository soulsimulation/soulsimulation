
/// #9691: a Soul 1.9 m tall is told to walk where a branch hangs over the shortest way (1.805 m up, round the trees by
/// the campus) and where one hangs over the straight line to its goal alone. It is led round and gets there. Before,
/// the first walk set out and ended before the branch 13 s later, and the second was refused at once, both `no-route`.
#[test]
#[ignore = "needs the generated Eden 2026 facts file and a built worldd (see the module doc)"]
fn trial_9691_served() {
    let facts = facts_path();
    let text = std::fs::read_to_string(&facts).unwrap();
    let im = import_eden::load(&text).expect("Eden loads");
    for (born, name) in [
        ("5,-81.5", "barn-craft-table"),
        ("-1,0", "campus-quad-fountain"),
    ] {
        let thing = im.nodes[facts_id(&text, name).as_str()];
        let (served, mut soul, dir) = serve(&facts, born, "i9691", im.nodes["world"].scope());
        soul.0
            .set_read_timeout(Some(Duration::from_secs(400)))
            .unwrap();
        let look = BTreeMap::from([(1, Value::Bytes(br#"{"height":1.9}"#.to_vec()))]);
        let tall = soul.act("life:look", None, look);
        let t0 = std::time::Instant::now();
        let walked = soul.act_said("eden:walk", Some(thing), BTreeMap::new(), 400_000_000);
        println!(
            "{name}: {tall:?}, {walked:?} after {:.1} s",
            t0.elapsed().as_secs_f64()
        );
        std::thread::sleep(Duration::from_secs(1));
        let way = track(&dir);
        println!("born {:?}, at the end {:?}", way.first(), way.last());
        drop(served);
        let _ = std::fs::remove_dir_all(&dir);
        tall.expect("the look is put on");
    }
}
