
/// Trial only (#9515): seeds the world, then the two speakers talk to Ada, each step when the harness says so.
#[test]
#[ignore = "driven by the harness"]
fn speak() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k}"));
    let root = PathBuf::from(var("SPEAK_ROOT"));
    let lines: usize = var("SPEAK_LINES").parse().unwrap();
    let (dir, lineage, ground, souls) = seed(&root);
    let socket = PathBuf::from(var("SPEAK_SOCKET"));
    std::fs::write(root.join("ada"), Grant::Actor(Actor::Soul(souls[0])).to_text()).unwrap();
    let until = |step: &str| {
        let from = Instant::now();
        while !root.join(step).exists() {
            assert!(from.elapsed() < Duration::from_secs(180), "no {step}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    until("walk");
    let speaker = |n: usize| Speaker {
        soul: souls[n],
        lineage,
        socket: socket.clone(),
        link: None,
        sequence: 0,
    };
    speaker(0).walk(ground, -40_000, 30_000);
    let ada = body_of(&dir, souls[0]);
    let mut speakers = [speaker(1), speaker(2)];
    speakers[0].walk(ground, -40_000, 31_500);
    speakers[1].walk(ground, -38_500, 30_000);
    std::fs::write(root.join("walked"), "").unwrap();
    until("go");
    let wall = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    };
    let said = Arc::new(Mutex::new(std::fs::File::create(root.join("said")).unwrap()));
    let talk: Vec<_> = speakers
        .into_iter()
        .enumerate()
        .map(|(k, mut s)| {
            let said = said.clone();
            std::thread::spawn(move || {
                for n in (k..lines).step_by(2) {
                    // A whisper, a line that names her, and a line that is for nobody.
                    let (how, line) = match n % 4 {
                        0 => ("named", format!("{NAME}, line {n}.")),
                        2 => ("aloud", format!("it is warm, line {n}.")),
                        _ => ("whisper", format!("{NAME}, line {n}.")),
                    };
                    let sent = wall();
                    s.say((k == 1).then_some(ada), &line);
                    let took = format!("{n} {how} {sent} {}\n", wall());
                    said.lock().unwrap().write_all(took.as_bytes()).unwrap();
                    std::thread::sleep(PAUSE);
                }
            })
        })
        .collect();
    for t in talk {
        t.join().expect("a speaker");
    }
    std::fs::write(root.join("spoke"), "").unwrap();
}
