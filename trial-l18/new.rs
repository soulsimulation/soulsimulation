    #[test]
    fn a1_committed_parts_feed_the_hub_on_the_view_tier() {
        let feed = start().unwrap();
        let w = toggles::World::build(1, 2, 0);
        let (body, thing) = w.pairs[0];
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.tick = Duration::from_millis(10);
        cfg.measures = false;
        cfg.served = Some(feed.clone());
        let world =
            answers::start(w.replica, toggles::rules(), Mem::with(Vec::new()), cfg).unwrap();

        let (ours, mut gateway) = UnixStream::pair().unwrap();
        std::thread::spawn(move || serve(&feed, 1, ours));
        // Bounds a hung test alone: each read below waits for a frame that is due.
        gateway
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        // Subscribes to the toggled thing's node at counts, as soul `body` (the gateway resolved its audience).
        let subscribe = |gateway: &mut UnixStream, n: u64| {
            let scope = Value::Map([(1, thing.to_value())].into());
            let request = Value::Map(
                [
                    (1, Value::Array(vec![scope])),
                    (2, Value::Uint(4)),
                    (3, Value::Uint(1_000)),
                ]
                .into(),
            );
            let f = encode(&Value::Map(
                [
                    (1, Value::Uint(n)),
                    (2, request),
                    (3, Value::Array(vec![body.to_value()])),
                ]
                .into(),
            ))
            .unwrap();
            let len = u32::try_from(f.len()).unwrap().to_be_bytes();
            gateway.write_all(&len).unwrap();
            gateway.write_all(&f).unwrap();
        };
        // What comes up to and with the grant of subscription `n`: each item's subscription and kind.
        let to_grant = |gateway: &mut UnixStream, n: u64| {
            let mut items = Vec::new();
            while items.last() != Some(&(n, 5)) {
                let m = read(gateway).unwrap_or_else(|| panic!("the grant of {n}: {items:?}"));
                let (Some(Value::Uint(to)), Some(k)) = (m.get(&1), m.get(&2).and_then(kind)) else {
                    panic!("an item: {m:?}")
                };
                items.push((*to, k));
            }
            items
        };
        // The grant is read before the thing is toggled (#11436): it is switched on once and never off, so nothing
        // else would be committed for a subscription that came after.
        subscribe(&mut gateway, 7);
        assert_eq!(to_grant(&mut gateway, 7), vec![(7, 5)], "the grant first");
        let (reply, answer) = channel();
        assert!(world.door().arrive(toggle(body, thing, 1), reply));
        answer
            .recv_timeout(Duration::from_secs(5))
            .expect("an answer");
        // A record goes to the tier before its answers leave, and the tier reads one thing after another: all that
        // the toggle's brings the first subscription comes before the grant of one asked for now.
        subscribe(&mut gateway, 8);
        let items = to_grant(&mut gateway, 8);
        assert!(
            items.contains(&(7, 4)),
            "the node's count, from a committed part: {items:?}"
        );
        world.stop();
    }
