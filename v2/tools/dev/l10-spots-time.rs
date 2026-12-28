
/// Trial only: how long a refusal takes in the public map, and how long the world's clock stands still meanwhile, with 30
/// Souls who walk to and fro all the time.
#[test]
fn trial_how_long_a_refusal_takes() {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    let s = Seats::new("trial-spots");
    let ticks = s.socket.with_file_name("ticks.txt");
    let _served = serve_env(&s.w, &s.socket, None, &[("WORLDD_TRIAL_TICKS", ticks.to_str().unwrap())]);
    _served.line("listening ", 120);
    let (copy, _) = served_copy(&s.w);
    let mut souls = Vec::new();
    for (n, id) in s.w.souls.iter().enumerate() {
        let mut soul = Hand::new(&s.socket, &s.w, *id);
        s.goes(&mut soul, [n as i64 % 15 * 3, 1 + n as i64 / 15]);
        souls.push(soul);
    }
    let (t, mut things) = (copy.tree(), 0);
    let mut stack = vec![t.handle(s.w.ground).unwrap()];
    while let Some(h) = stack.pop() {
        things += 1;
        stack.extend(t.children(h).unwrap_or(&[]));
    }
    println!("TIME world: {things} things, {} Souls", souls.len());
    let post = || BTreeMap::from([solid([300, 300], 900)]);
    let named = |n: u64, at| {
        let mut op = s.thing(at, post());
        if let Op::Place { name, .. } = &mut op {
            *name = n;
        }
        op
    };
    s.edit(&[s.thing([10, 9], bench())]);
    s.edit(&[named(1, [20, 9]), named(2, [30, 9])]);
    let unix = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as u64;
    // The gaps between two ticks' beginnings from `from` to `to`, µs, longest first.
    let gaps = |from: u64, to: u64| {
        let text = std::fs::read_to_string(&ticks).unwrap();
        let at = text.lines().filter_map(|l| l.parse::<u64>().ok());
        let at: Vec<u64> = at.filter(|t| (from..=to).contains(t)).collect();
        let mut g: Vec<u64> = at.windows(2).map(|w| w[1] - w[0]).collect();
        g.sort_unstable_by(|a, b| b.cmp(a));
        g
    };
    let told = |what: &str, g: &[u64]| {
        let over = |ms: u64| g.iter().filter(|g| **g > ms * 1000).count();
        let ms = |k: usize| g.get(k).map_or(0, |g| g / 1000);
        println!(
            "GAPS {what}: {} ticks, longest {} {} {} ms, one in a hundred over {} ms; over 60 ms {}, over 100 ms {}",
            g.len() + 1, ms(0), ms(1), ms(2), ms(g.len() / 100), over(60), over(100)
        );
    };
    let (stop, walks) = (AtomicBool::new(false), AtomicU64::new(0));
    let (ground, spots): (Id, Vec<[Vec3; 2]>) = (s.w.ground, (0..30).map(|n: i64| {
        let at = |z: i64| v3((s.at.0 + n % 15 * 3) * M, 0, (s.at.1 + z + n / 15) * M);
        [at(1), at(5)]
    }).collect());
    let rows: [(&str, Vec<Op>); 4] = [
        ("free ground, checked", vec![s.thing([40, 9], bench())]),
        ("a bench on a bench", vec![s.thing([10, 9], bench())]),
        ("a post on a post", vec![named(1, [20, 9])]),
        ("two of one edit, no spot passes", vec![named(1, [20, 9]), named(2, [30, 9])]),
    ];
    std::thread::scope(|scope| {
        for (mut soul, to) in souls.into_iter().zip(spots) {
            let (stop, walks) = (&stop, &walks);
            scope.spawn(move || {
                for k in 0.. {
                    if stop.load(Relaxed) {
                        break;
                    }
                    soul.walk_to(ground, to[(k + 1) % 2]);
                    let _ = socket_end(&mut soul.s);
                    walks.fetch_add(1, Relaxed);
                }
            });
        }
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            pass(&s.w, Duration::from_secs(5));
            let from = unix();
            std::thread::sleep(Duration::from_secs(10));
            told("nothing asked", &gaps(from, unix()));
            for (what, ops) in &rows {
                let (mut took, mut all) = (Vec::new(), Vec::new());
                let (mut last, mut stale) = (String::new(), 0);
                for _ in 0..20 {
                    let mut link = connect_socket(&s.socket);
                    link.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
                    let planned = served_copy(&s.w).0.version();
                    let bytes = edit_batch_intent(&s.w, s.author.1, s.seq(), planned, ops.clone());
                    let mut i = Intent::read(&bytes).unwrap();
                    i.parameters = replica::edit::wire::with_check(i.parameters, true);
                    let bytes = encode(&i.to_value()).unwrap();
                    let (from, at) = (Instant::now(), unix());
                    link.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes()).unwrap();
                    link.write_all(&bytes).unwrap();
                    let got = socket_end(&mut link);
                    took.push(from.elapsed().as_millis());
                    std::thread::sleep(Duration::from_millis(300));
                    all.extend(gaps(at - 60_000, unix()));
                    stale += usize::from(got.kind == 2 && got.reason != "edit.overlaps-thing");
                    last = format!("{} {} {}", got.kind, got.reason, got.detail);
                }
                took.sort_unstable();
                all.sort_unstable_by(|a, b| b.cmp(a));
                println!("TIME {what}: least {} middle {} most {} ms, of 20; {stale} otherwise refused; {last}", took[0], took[10], took[19]);
                told(what, &all);
                std::thread::sleep(Duration::from_millis(2300));
                let health = std::fs::read_to_string(s.socket.with_file_name("health.json")).unwrap_or_default();
                let part = |k: &str| health.find(k).map_or("", |i| &health[i..(i + 420).min(health.len())]);
                println!("STAGES {what}: {}", part("\"last_us\""));
            }
        }));
        stop.store(true, Relaxed);
        println!("TIME walks ended: {}", walks.load(Relaxed));
        run.unwrap();
    });
}
