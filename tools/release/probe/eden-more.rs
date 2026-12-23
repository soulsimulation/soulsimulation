
/// Trial only (#8061): from the one place of 1032 where the searched route itself passes under a branch too low for a
/// 1.9 m body: what its Soul is told, and when, for a climb and for a walk.
#[test]
#[ignore = "trial"]
fn trial_8061_under_a_branch() {
    let facts = facts_path();
    let text = std::fs::read_to_string(&facts).unwrap();
    let im = import_eden::load(&text).expect("Eden loads");
    for (verb, name) in [("eden:climb", "barn-ladder"), ("eden:walk", "barn-craft-table")] {
        let thing = im.nodes[facts_id(&text, name).as_str()];
        let (served, mut soul, dir) = serve(&facts, "5,-81.5", "t8061b", im.nodes["world"].scope());
        soul.0
            .set_read_timeout(Some(Duration::from_secs(400)))
            .unwrap();
        let look = BTreeMap::from([(1, Value::Bytes(br#"{"height":1.9}"#.to_vec()))]);
        println!("BRANCH the look: {:?}", soul.act("life:look", None, look));
        for turn in 0..2 {
            let t0 = std::time::Instant::now();
            let said = soul.act_said(verb, Some(thing), BTreeMap::new(), 300_000_000);
            std::thread::sleep(Duration::from_millis(500));
            let way = track(&dir);
            println!(
                "BRANCH {verb} {turn}: {said:?} after {:.1} s; from {:?} to {:?}",
                t0.elapsed().as_secs_f64(),
                way.first(),
                way.last()
            );
            if said.is_ok() {
                break;
            }
        }
        drop(served);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
