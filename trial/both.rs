
    // TRIAL ONLY (#10989): one world under the released engine and this one, by turns.
    fn begin(bin: &str, dir: &Path, n: u32) -> Served {
        let err = std::fs::File::create(dir.with_extension(format!("err-{n}"))).unwrap();
        let mut child = Command::new(bin)
            .args(["serve", "--dir"])
            .arg(dir)
            .env("WORLDD_WIND_DOWN", "3,3,1,1,12")
            .stdout(Stdio::piped())
            .stderr(err)
            .spawn_world()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
            line.clear();
        }
        assert!(line.contains("listening "), "start {n}: {}", std::fs::read_to_string(dir.with_extension(format!("err-{n}"))).unwrap());
        std::thread::spawn(move || {
            let mut rest = String::new();
            while out.read_line(&mut rest).unwrap_or(0) > 0 {
                rest.clear();
            }
        });
        Served(child)
    }

    /// Every record on the wind-down: its events' names, and what it sets the field to.
    fn said(dir: &Path) -> Vec<(i64, Vec<String>, Option<(u64, i64)>)> {
        let bytes = std::fs::read(dir.join("log")).unwrap();
        let mut out = Vec::new();
        for r in sim::log::recover(&bytes).unwrap().records {
            if sim::recorder::is_input(&r) {
                continue;
            }
            let Ok(p) = Part::read(&r) else { continue };
            for e in &p.effects {
                let names: Vec<String> = e.events.iter().flatten().map(|v| v.name.as_str().to_owned())
                    .filter(|n| skills::wind_down::EVENTS.contains(&n.as_str())).collect();
                let set = match &e.body {
                    replica::effects::Body::Changes(cs) => cs.iter().find_map(|c| match &c.change {
                        replica::effects::Change::Set { field, to, .. } if *field == replica::wind_down::F_WIND_DOWN => {
                            Some(replica::wind_down::read(to).expect("it reads"))
                        }
                        _ => None,
                    }),
                    _ => None,
                };
                if !names.is_empty() || set.is_some() {
                    out.push((e.envelope.at, names, set));
                }
            }
        }
        out
    }

    /// The body's field as a page that opens the world now gets it: the stream's starting picture, then with each part.
    fn page(dir: &Path) -> (Vec<Option<(u64, i64)>>, usize) {
        use replica::stream::{Pointer, public::PublicPlayer};
        let told = std::fs::read_to_string(dir.join("views/world.json")).unwrap();
        let at = told.split("\"stream\":\"").nth(1).unwrap().split('"').next().unwrap();
        let stream = dir.join(at);
        let Ok(bytes) = std::fs::read(stream.join("pointer")) else { return (vec![None], 0) };
        let pointer = Pointer::read(&bytes).unwrap();
        let Value::Map(fields) = decode(&bytes).unwrap().value else { panic!("a map") };
        let Some(Value::Bytes(generation)) = fields.get(&8) else { panic!("a baseline") };
        let parts = stream.join("g").join(replica::encode::to_hex(generation));
        let baseline = std::fs::read(parts.join("baseline")).unwrap();
        let headers = stream.ancestors().nth(3).unwrap().join("headers");
        let header = std::fs::read(headers.join(replica::encode::to_hex(&pointer.header))).unwrap();
        let mut player = PublicPlayer::start(&header, &baseline).expect("the public reader");
        let field = |state: &Value| -> Option<(u64, i64)> {
            let Value::Map(s) = state else { panic!("a state") };
            let Value::Array(nodes) = &s[&2] else { panic!("nodes") };
            nodes.iter().find_map(|row| {
                let Value::Array(row) = row else { return None };
                let Value::Map(n) = &row[1] else { return None };
                let Some(Value::Map(f)) = n.get(&5) else { return None };
                f.get(&replica::wind_down::F_WIND_DOWN).and_then(replica::wind_down::read)
            })
        };
        let mut seen = vec![field(player.state())];
        let count = pointer.newest.map_or(0, |n| n + 1);
        for n in 0..count {
            player.play(&std::fs::read(parts.join(n.to_string())).unwrap()).expect("the part plays");
            let now = field(player.state());
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        (seen, count as usize)
    }

    fn copy(from: &Path, to: &Path) {
        assert!(Command::new("cp").arg("-R").arg(from).arg(to).status().unwrap().success());
    }

    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        for _ in 0..240 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        panic!("not in time: {what}");
    }

    #[test]
    fn l18_one_world_under_both_engines() {
        let (old, new) = (std::env::var("WORLDD_OLD").unwrap(), env!("CARGO_BIN_EXE_worldd"));
        let keep = PathBuf::from(std::env::var("L18_OUT").unwrap());
        std::fs::create_dir_all(&keep).unwrap();
        let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
        let dir = keep.join("world");
        let facts = keep.join("facts.json");
        std::fs::write(&facts, testworld::generate(1, 0).unwrap().text).unwrap();
        let seeded = Command::new(&old).args(["seed", "--facts"]).arg(&facts).arg("--dir").arg(&dir)
            .args(["--entries", &format!("{root}/content/kinds/doors"), "--souls", "0", "--at", "-40,30"]).output().unwrap();
        assert!(seeded.status.success(), "{}", String::from_utf8_lossy(&seeded.stderr));
        let lineage = Scope([0xd1; 16]);
        let asleep = |d: &[(i64, Vec<String>, Option<(u64, i64)>)]| d.iter().any(|(_, n, _)| n.iter().any(|n| n == "souls:asleep"));

        // 1. The released engine: a Soul joins, its agent goes, it falls asleep. No field.
        let w = begin(&old, &dir, 1);
        let mut soul = connect(&dir, 0, lineage);
        soul.act(JOIN, None, BTreeMap::new()).expect("born");
        drop(soul);
        wait("asleep under the released engine", || asleep(&said(&dir)));
        std::thread::sleep(Duration::from_secs(2));
        drop(w);
        let one = said(&dir);
        eprintln!("1 released: {one:?}");
        assert!(one.iter().all(|(_, _, set)| set.is_none()));

        // 2. This engine on it: the field, in one record without an event; and in the picture a page gets.
        let w = begin(new, &dir, 2);
        wait("the page's picture says asleep", || dir.join("views/world.json").exists() && page(&dir).0.last().copied().flatten().is_some_and(|s| s.0 == 3));
        std::thread::sleep(Duration::from_secs(2));
        let two = said(&dir);
        eprintln!("2 this engine: {:?}; the page: {:?}", &two[one.len()..], page(&dir));
        assert_eq!(two[..one.len()], one[..]);
        assert_eq!(two.len(), one.len() + 1);
        assert!(two[one.len()].1.is_empty() && two[one.len()].2.unwrap().0 == 3);
        drop(w);
        copy(&dir.join("views"), &keep.join("asleep"));

        // 3. Back under the released engine: it starts, serves, wakes the Soul by its agent's act, says so.
        let w = begin(&old, &dir, 3);
        let mut soul = connect(&dir, 50, lineage);
        soul.act("eden:walk", ground(&dir), BTreeMap::from([(1, Value::Array(vec![int(-42_000_000), Value::Uint(0), int(30_000_000)]))]))
            .map(|_| ()).or_else(|e| { eprintln!("3 its walk: {e}"); Ok::<(), String>(()) }).unwrap();
        wait("awake under the released engine", || said(&dir).last().is_some_and(|(_, n, _)| n.iter().any(|n| n == "souls:awake")));
        std::thread::sleep(Duration::from_secs(1));
        drop(soul);
        drop(w);
        let three = said(&dir);
        eprintln!("3 released again: {:?}", &three[two.len()..]);
        let err = std::fs::read_to_string(dir.with_extension("err-3")).unwrap();
        eprintln!("3 what it said on the way: {err}");

        // 4. This engine again, at once: what the field says is right again.
        let w = begin(new, &dir, 4);
        wait("this engine's word", || said(&dir)[three.len()..].iter().any(|(_, _, set)| set.is_some()));
        let four = said(&dir);
        eprintln!("4 this engine again: {:?}; the page: {:?}", &four[three.len()..], page(&dir));
        assert!(four[three.len()].1.is_empty() && [0, 1].contains(&four[three.len()].2.unwrap().0));
        // It falls asleep once more, now said with its events: then somebody opens the world.
        wait("asleep under this engine", || said(&dir).last().is_some_and(|(_, n, set)| n.iter().any(|n| n == "souls:asleep") && set.is_some_and(|s| s.0 == 3)));
        wait("the page's picture says asleep", || page(&dir).0.last().copied().flatten().is_some_and(|s| s.0 == 3));
        let mut soul = connect(&dir, 90, lineage);
        let _ = soul.act("eden:walk", ground(&dir), BTreeMap::from([(1, Value::Array(vec![int(-42_000_000), Value::Uint(0), int(30_000_000)]))]));
        wait("the page's picture says awake", || page(&dir).0.last().copied().flatten().is_some_and(|s| s.0 == 0));
        let all = said(&dir);
        eprintln!("4 to the end: {:?}; the page: {:?}", &all[four.len()..], page(&dir));
        drop(w);
        copy(&dir.join("views"), &keep.join("awake"));
    }

    fn ground(dir: &Path) -> Option<Id> {
        read_log(dir).into_iter().find_map(|s| match s {
            Seen::Row(_, _, g, ..) => Some(g),
            _ => None,
        })
    }
}
