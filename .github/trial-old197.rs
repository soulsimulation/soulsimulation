
/// Trial (#9986): 0.197's program on the files that the build named by NEW_WORLDD leaves after damage, and that build
/// again on what 0.197 leaves.
#[allow(clippy::disallowed_methods)]
#[test]
fn trial_9986_an_older_program_on_the_mended_files() {
    let d = scratch("t9986");
    let (dir, soul, root, ground) = seeded(&d);
    let socket = d.join("s");
    let lines = ["the first is hidden", "the second is damaged", "the third is held back"];
    let w = serve(&dir, &socket);
    let mut s = connect(&socket);
    for (n, line) in lines.iter().enumerate() {
        walk_with_words(&mut s, soul, root.scope(), ground, n as u64 + 1, line);
        assert_eq!(answer(&mut s), (1, String::new()), "a receipt");
    }
    w.line("worldd: started at tick");
    drop(s);
    w.kill();
    let words = dir.join("log.text");
    let open = || {
        let minter = Minter::new(worldd::words::scope(root.scope()));
        Store::open_dir(&words, minter).expect("0.197 opens it")
    };
    let body = born_body(&dir.join("log"), soul);
    let god = Id::new(root.scope(), 1).unwrap();
    let refs = references_in(&dir.join("log"));
    let t = open();
    let ids = lines.map(|line| {
        let is = |r: &&Id| t.read(**r, &[body]).is_ok_and(|b| b == line.as_bytes());
        *refs.iter().find(is).expect("said")
    });
    t.remove(ids[0], god, 7, Grade::Hidden).unwrap();
    t.close();
    let (text, list) = (words.join("text"), words.join("removed"));
    let place = |line: &str| {
        let b = std::fs::read(&text).unwrap();
        b.windows(line.len()).position(|w| w == line.as_bytes())
    };
    let mut b = std::fs::read(&text).unwrap();
    let at = place(lines[1]).unwrap();
    b[at..at + 3].fill(0xee);
    std::fs::write(&text, b).unwrap();
    let mut b = std::fs::read(&list).unwrap();
    b[10..20].fill(0xee);
    std::fs::write(&list, b).unwrap();

    let new = std::env::var("NEW_WORLDD").expect("the new program");
    let start_new = |what: &str| {
        let log = d.join("new.log");
        let out = std::fs::File::create(&log).unwrap();
        let mut child = Command::new(&new)
            .args(["serve", "--dir"])
            .arg(&dir)
            .arg("--socket")
            .arg(&socket)
            .args(["--checkpoint-every", "2048"])
            .env_remove("SOULS_BACKUP_URL")
            .env_remove("SOULS_BACKUP_KEY_FILE")
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("the new program starts");
        let end = Instant::now() + Duration::from_secs(60);
        let said = loop {
            let said = std::fs::read_to_string(&log).unwrap();
            if said.contains("worldd: started at tick") || Instant::now() > end {
                break said;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let _ = child.kill();
        let _ = child.wait();
        assert!(said.contains("worldd: started at tick"), "{what}: {said}");
        for l in said.lines().filter(|l| l.contains("kept words")) {
            println!("{what}: {l}");
        }
        said
    };
    let said = start_new("the new one on the damage");
    assert!(said.contains("1 lost") && said.contains("2 held back"), "{said}");

    let w = serve(&dir, &socket);
    println!("0.197 on the mended files: {}", w.line("worldd: started at tick"));
    w.kill();
    let t = open();
    let read = |t: &Store| {
        ids.map(|r| match t.read(r, &[body]) {
            Ok(b) => String::from_utf8(b).unwrap(),
            Err(e) => e.name.to_owned(),
        })
    };
    assert_eq!(read(&t), ["removed", "text-unknown", "removed"]);
    let more = t.write(b"said to 0.197", replica::world_model::Audience::Everyone, body);
    assert!(!refs.contains(&more.unwrap()), "a reference of its own");
    // Shown by a person there, then every word of that author erased.
    t.restore(ids[2], god, 8).unwrap();
    assert_eq!(read(&t), ["removed", "text-unknown", lines[2]]);
    let theirs = t.written_by(&std::collections::BTreeSet::from([body]));
    let theirs: Vec<Id> = theirs.iter().map(|w| w.reference).collect();
    assert!(theirs.contains(&ids[2]));
    t.remove_all(&theirs, god, 9, Grade::Erased).unwrap();
    assert_eq!(read(&t), ["removed", "text-unknown", "removed"]);
    t.close();
    assert!(place(lines[0]).is_none() && place(lines[2]).is_none(), "erased");

    start_new("the new one on what 0.197 left");
    assert!(place(lines[0]).is_none() && place(lines[2]).is_none(), "erased");
    let w = serve(&dir, &socket);
    w.line("worldd: started at tick");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}
