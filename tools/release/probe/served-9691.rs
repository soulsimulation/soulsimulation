
/// Trial only (#9691): a Soul 1.9 m tall is told to walk from one point to another, `PAIRS` = `x,z>x,z x,z>x,z` (mm).
#[test]
#[ignore = "trial"]
fn trial_9691_served() {
    let facts = facts_path();
    let text = std::fs::read_to_string(&facts).unwrap();
    let im = import_eden::load(&text).expect("Eden loads");
    let ground = im.nodes["ground"];
    let int = |v: i64| u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint);
    let at = |s: &str| {
        let (x, z) = s.split_once(',').unwrap();
        [x, z].map(|v| v.parse::<i64>().unwrap())
    };
    for pair in std::env::var("PAIRS").unwrap().split_whitespace() {
        let (from, to) = pair.split_once('>').map(|(a, b)| (at(a), at(b))).unwrap();
        // A Soul is born a metre east of the point given.
        let born = format!("{},{}", (from[0] - 1000) as f64 / 1e3, from[1] as f64 / 1e3);
        let (served, mut soul, dir) = serve(&facts, &born, "t9691", im.nodes["world"].scope());
        (soul.0.set_read_timeout(Some(Duration::from_secs(400)))).unwrap();
        let look = BTreeMap::from([(1, Value::Bytes(br#"{"height":1.9}"#.to_vec()))]);
        let tall = soul.act("life:look", None, look);
        let t0 = std::time::Instant::now();
        let point = Value::Array(vec![int(to[0] * 1000), int(0), int(to[1] * 1000)]);
        let walked = soul.act_said("eden:walk", Some(ground), BTreeMap::from([(1, point)]), 400_000_000);
        let took = t0.elapsed().as_secs_f64();
        std::thread::sleep(Duration::from_secs(1));
        let way = track(&dir);
        let place = |p: Option<&(u64, Id, f64, f64)>| p.map(|p| [p.2, p.3]);
        println!("SERVED {pair}: look {}, walk {walked:?} after {took:.1} s, born {:?}, at the end {:?}", tall.is_ok(), place(way.first()), place(way.last()));
        drop(served);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
