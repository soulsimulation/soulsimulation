    /// Trial only (#10008): what a start asks of its store when it has three days of closed minutes.
    #[test]
    fn m10008_what_a_start_asks_of_its_store() {
        use archive::script;
        use directoryd::directory::stand_in::{KEY_ID, StandIn, TALLY};
        use sim::checkpoint::{Blobs, Checkpoints};
        type Parts = std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>;
        for fork in [false, true] {
            let dir = std::env::temp_dir().join(format!("m10008-{fork}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("w")).unwrap();
            let made: Parts = Parts::default();
            let logged = std::rc::Rc::clone(&made);
            let mut w = script::world(
                1,
                2,
                Some(Box::new(move |b: &[u8]| {
                    logged.borrow_mut().push(b.to_vec())
                })),
            );
            let base = fork.then(|| {
                let folder = dir.join("checkpoint");
                let mut kept = Checkpoints::open(&folder, 1 << 20, Blobs::default()).unwrap();
                let version = replica::ids::Version {
                    lineage: w.header.lineage,
                    zone: w.header.zone,
                    epoch: w.header.epoch,
                    sequence: w.tree.next(),
                };
                kept.take(&mut w.tree, version, 0, b"a fork").unwrap();
                kept.wait().unwrap();
                made.borrow_mut().clear();
                let bytes = std::fs::read(folder.join("ckpt-00000000000000000000")).unwrap();
                ArchiveBase::read(w.header.stored(), &bytes).unwrap()
            });
            // Three days, a part each 20 s.
            for t in 0..3 * 24 * 60 * 3u64 {
                script::tick(&mut w, t * 400, 2, 60 * 60 * 20);
            }
            let parts = made.borrow().clone();
            let node = w.tree.node(w.tree.root()).unwrap();
            let (root, kind, header) = (node.id(), node.kind().clone(), w.header.clone());
            let s = StandIn::start(1000).unwrap();
            let start = |what: &str, from: usize| {
                TALLY.lock().unwrap().clear();
                let keys = |k: &str| match k {
                    "AWS_ACCESS_KEY_ID" => KEY_ID.to_owned(),
                    "AWS_SECRET_ACCESS_KEY" => "stand-in-secret".to_owned(),
                    _ => String::new(),
                };
                let bucket =
                    supervisor::bucket::Bucket::parse(&format!("{}/w", s.url("souls")), keys)
                        .unwrap()
                        .for_world();
                let again = Again::new(
                    Under {
                        store: Shared(Arc::new(Patient::new(bucket.into()))),
                        prefix: "h/w/".into(),
                    },
                    dir.join("w").join("history"),
                    header.stored().to_vec(),
                );
                let (header, kind, base) = (header.clone(), kind.clone(), base.clone());
                let open = move || -> Result<Archiver<Again>, Refusal> {
                    let mut a = match &base {
                        Some(base) => Archiver::open_based(again.clone(), "", base)?,
                        None => Archiver::open(again.clone(), "", &header, root, kind.clone())?,
                    };
                    a.packer.set_target(256 << 10);
                    again.put("header", header.stored(), When::Absent)?;
                    again.restore_public()?;
                    Ok(a)
                };
                let minter = replica::ids::Minter::new(Scope([7; 16]));
                let words = dir.join("w").join("log.text");
                let text = Arc::new(sim::text::Store::open_dir(&words, minter).unwrap());
                let (tx, rx) = channel();
                let handover = Handover::new(1 << 40);
                let feed = Feed {
                    rx,
                    handover: Arc::clone(&handover),
                    log: LogReader {
                        path: dir.join("log"),
                        at: None,
                    },
                    based: fork,
                    base: 0,
                    cut: if fork { 0 } else { from as u64 },
                };
                let mut off = Off {
                    ship: channel().0,
                    archive: Some(tx),
                    handover,
                    parts: from as u64,
                    based: fork,
                    archive_base: 0,
                    mark: shipping::Mark::default(),
                    floor: None,
                };
                let began = std::time::Instant::now();
                for (n, p) in parts.iter().enumerate().skip(from) {
                    off.take(n as u64, p, false);
                }
                let thread = archiving(open, feed, text, |_| {}, &[5, 10]);
                drop(off);
                thread.join().unwrap().unwrap();
                let took = began.elapsed().as_secs_f64();
                let mut sums = BTreeMap::<String, u64>::new();
                for (method, target) in TALLY.lock().unwrap().iter() {
                    let class = if target.contains('?') {
                        "list"
                    } else if target.contains("/bundles/") && !target.ends_with("/index") {
                        "minute"
                    } else if target.contains("/bundles/") {
                        "day's list of minutes"
                    } else if target.contains("/history/") {
                        "events and counts"
                    } else if target.contains("/archive/") {
                        "private archive"
                    } else {
                        "other"
                    };
                    *sums.entry(format!("{method} {class}")).or_default() += 1;
                }
                let all: u64 = sums.values().sum();
                println!(
                    "MEASURE fork {fork}, {what}: {} parts, {all} requests, {took:.1} s: {sums:?}",
                    parts.len()
                );
            };
            let cut = parts.len() - 200;
            start("first, an empty store", 0);
            let first = s.paths();
            start("again, its log never cut", 0);
            start("again, its log cut", cut);
            let _ = std::fs::remove_file(dir.join("w").join("history.pending"));
            start("again, the list of what is copied is gone", cut);
            s.stall_calls(usize::MAX, std::time::Duration::from_millis(5), "");
            start("again, each request 5 ms more", cut);
            println!(
                "MEASURE fork {fork}: {} objects after the first, the same after the last: {}",
                first.len(),
                first == s.paths()
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
