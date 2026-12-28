
/// Trial only: 200 Souls, 40 things each with a wall before it, everybody walks to another every 10 s.
#[test]
fn l22_ticks() {
    let g = ground();
    let place = |k: i64| Vec3::new(-70_000_000 + (k % 8) * 6_000_000, 0, 20_000_000 - (k / 8) * 6_000_000);
    let mut built = vec![create(g, OPEN_GROUND, zone_place(), Vec3::ZERO)];
    for k in 0..40 {
        built.push(create(id(5_000 + k), VESSEL, g, place(k as i64)));
    }
    let mut who = Vec::new();
    for k in 0..200i64 {
        let t = place(k % 40);
        let at = Vec3::new(t.x - 2_000_000 + (k / 40) * 1_000_000, 0, t.z + 2_600_000);
        who.push((id(6_000 + k as u64), at));
        built.push(create(id(6_000 + k as u64), WALKER, g, at));
    }
    let bodies = who.clone();
    let make = move || {
        let mm = |v: i64| v / 1_000;
        let all: Vec<[i64; 4]> = (0..40)
            .flat_map(|k| {
                let p = place(k);
                [[mm(p.x), mm(p.z), 400, 300], [mm(p.x), mm(p.z) + 900, 1_500, 50]]
            })
            .collect();
        let town = super::blocked_by_whom::town_walled(Vec3::ZERO, &all);
        super::blocked_by_whom::standing(town, &bodies, &[])
    };
    let kinds = Json::Obj(Vec::new());
    let run = lockstep_kinds(world_of(zone_place(), built), make, Mem::with(Vec::new()), kinds);
    let mut heard = Vec::new();
    for round in 0..6u64 {
        for (k, (b, _)) in who.iter().enumerate() {
            let (reply, rx) = std::sync::mpsc::channel();
            let to = id(5_000 + (k as u64 + round * 3) % 40);
            let bytes = intent_bytes(*b, round + 1, "test:walk", Some(to), BTreeMap::new());
            let tick = 1 + round as i64 * 200 + (k % 20) as i64;
            run.world.events.send(answers::Event::ArrivalAt { tick, bytes, reply }).unwrap();
            heard.push(rx);
        }
    }
    let mut took = Vec::new();
    for tick in 1..=1_300 {
        let (done, ran) = std::sync::mpsc::channel();
        let was = std::time::Instant::now();
        run.world.events.send(answers::Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        took.push(was.elapsed().as_micros());
    }
    run.stop();
    let mut said = BTreeMap::<String, usize>::new();
    for rx in heard {
        let last = rx.try_iter().filter(|f| answers::progress_of(f).is_none()).last();
        let word = last.map_or("none".into(), |f| answer_in(&f).1.map_or_else(|e| e, |_| "done".into()));
        *said.entry(word).or_default() += 1;
    }
    let sum: u128 = took.iter().sum();
    took.sort_unstable();
    println!("TICKS sum {} ms, median {} us, p95 {} us, p99 {} us, most {} us; {said:?}", sum / 1000, took[650], took[1235], took[1287], took[1299]);
}
