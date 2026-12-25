
/// N30 probe: a car that stands where every car starts, turned each way, its second rider out beside it, and what the
/// next steer comes to.
#[test]
fn n30_yaws() {
    let next = std::sync::atomic::AtomicI64::new(0);
    let one = |k: i64| {
        let yaw = k * 10_000;
        let place = Place::with(&format!("n30y-{k}"), &[Thing { yaw, ..CAR }]);
        let served = serve(&place.dir);
        let mut who: Vec<(Client, Id)> = (1..=4).map(|n| place.join(n)).collect();
        who[0].0.form("ride", place.thing);
        for w in &mut who[1..] {
            w.0.form("board", place.thing);
        }
        let second = who[1].1;
        who[1].0.form("stand", second);
        let stood = last_at(&place.on_foot(second));
        for to in [[330_000, -330_000], [20_000, -330_000]] {
            let at = place.ride().now();
            let begun = Instant::now();
            let said = who[0].0.act("carrier:steer", Some(place.thing), there(to));
            let ok = said.is_ok();
            println!("N30Y yaw {yaw} to {to:?} car {at:?} rider {stood:?} ms {} {}", begun.elapsed().as_millis(), said.map_or_else(|e| e, |()| "OK".into()));
            if ok {
                break;
            }
        }
        drop(served);
        place.end();
    };
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= 36 {
                        break;
                    }
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(k))).is_err() {
                        println!("N30Y yaw {} BROKEN", k * 10_000);
                    }
                }
            });
        }
    });
}
