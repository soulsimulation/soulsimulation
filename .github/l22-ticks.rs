
/// Trial only: each tick's time while `asks` are answered: (soul, tick, bytes); prints how the acts ended.
fn l22_timed(name: &str, run: Run, asks: Vec<(i64, Vec<u8>)>, until: i64, least_quarters: usize) {
    let mut heard = Vec::new();
    for (tick, bytes) in asks {
        let (reply, rx) = std::sync::mpsc::channel();
        run.world.events.send(answers::Event::ArrivalAt { tick, bytes, reply }).unwrap();
        heard.push(rx);
    }
    let mut took = Vec::new();
    for tick in 1..=until {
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
        if let Some(Err(why)) = last.as_ref().map(|f| answer_in(f).1) {
            if !said.contains_key(&why) {
                let words: String = String::from_utf8_lossy(last.as_ref().unwrap()).chars().filter(|c| !c.is_control()).collect();
                println!("WHY {why}: {words}");
            }
        }
        let word = last.map_or("none".into(), |f| answer_in(&f).1.map_or_else(|e| e, |_| "done".into()));
        *said.entry(word).or_default() += 1;
    }
    let sum: u128 = took.iter().sum();
    took.sort_unstable();
    let at = |p: usize| took[took.len() * p / 1000];
    println!("TICKS {name} sum {} ms, median {} us, p95 {} us, p99 {} us, most {} us; {said:?}", sum / 1000, at(500), at(950), at(990), took[took.len() - 1]);
    let walked = said.get("done").copied().unwrap_or(0) + said.get("walk.stopped-short").copied().unwrap_or(0);
    let all: usize = said.values().sum();
    assert!(walked * 4 >= all * least_quarters, "void: {said:?}");
}

/// 200 Souls on the square, 40 things each with a wall before it, everybody walks to another every 10 s.
#[test]
fn l22_ticks_walls() {
    let g = ground();
    let place = |k: i64| Vec3::new(-21_000_000 + (k % 8) * 6_000_000, 0, 12_000_000 - (k / 8) * 6_000_000);
    let mut built = vec![create(g, OPEN_GROUND, zone_place(), Vec3::ZERO)];
    for k in 0..40 {
        built.push(create(id(5_000 + k as u64), VESSEL, g, place(k)));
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
    let run = lockstep_on(world_of(zone_place(), built), make);
    let mut asks = Vec::new();
    for round in 0..3u64 {
        for (k, (b, _)) in who.iter().enumerate() {
            let to = id(5_000 + (k as u64 + round * 3) % 40);
            let bytes = intent_bytes(*b, round + 1, "test:walk", Some(to), BTreeMap::new());
            asks.push((1 + round as i64 * 200 + (k % 20) as i64, bytes));
        }
    }
    l22_timed("walls", run, asks, 800, 3);
}

/// Twenty tables on the square, each with one Soul still in the aisle and one who asks for the free seat past it.
#[test]
fn l22_ticks_seats() {
    let m = reel_at();
    let (mut places, mut walls, mut comers) = (Vec::new(), Vec::new(), Vec::<Comer>::new());
    for k in 0..20i64 {
        let (x, z) = ((k % 5) * 9_000 - 18_000 - m.x / 1_000, (k / 5) * 9_000 - 13_500 - m.z / 1_000);
        places.push([x + 549, z]);
        walls.extend([[x + 1_400, z - 1_200, 335, 25], [x + 1_400, z + 1_200, 335, 25]]);
        for col in [-1_100, 0, 1_100] {
            for (row, dir) in [(0, 1), (2_800, -1)] {
                for side in [-1, 1] {
                    for depth in [-150, 150] {
                        walls.push([x + row + depth, z + col + side * 160, 22, 22]);
                    }
                    walls.push([x + row - dir * 190, z + col + side * 200, 20, 20]);
                }
            }
        }
        comers.push(([x + 542, z - 1_112], None));
        comers.push(([x + 315, z - 2_835], Some((k as usize + 1, 1 + k))));
    }
    let what = Together { places, seats: true, piste: false, walls };
    let run = begun(&what, &comers, Mem::with(Vec::new()));
    let asks = (comers.iter().enumerate())
        .filter_map(|(k, (_, asks))| asks.map(|(place, tick)| (tick, join_bytes(&what, k, 1, place))))
        .collect();
    l22_timed("seats", run, asks, 1_600, 0);
}
