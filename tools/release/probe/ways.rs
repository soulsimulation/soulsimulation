
/// Trial only (#9691): every way from the 1032 places to the barn's ladder, for one build of the engine, one line each.
#[test]
#[ignore = "trial"]
fn trial_9691_ways() {
    use std::io::Write as _;
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(std::env::var("WAYS_OUT").unwrap()).unwrap());
    let ladder = import_eden::load(&text).unwrap().nodes["e_4f1db926"];
    let mut t = town_of(&text);
    let ground = t.ground;
    let (floor, foot, _) = t
        .view()
        .on_floor(ladder, Vec3::new(0, 0, 650_000))
        .expect("the ladder's foot on a floor");
    let grid = |x: std::ops::Range<i64>, z: std::ops::Range<i64>, by: i64| {
        let zs: Vec<i64> = z.step_by(by as usize).collect();
        x.step_by(by as usize)
            .flat_map(|x| zs.iter().map(move |&z| [x, z]).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let mut places = vec![[-12_000, -100_000]];
    places.extend(grid(500..6_600, -83_000..-77_000, 500));
    places.extend(grid(16_000..31_000, -50_000..-32_000, 1_000));
    places.extend(grid(-100_000..101_000, -140_000..41_000, 7_000));
    let mut who_n = 20_000u64;
    for height in [1_750, 1_800, 1_900] {
        let (mut n, mut there, mut steps, mut searches) = (0u32, 0u32, 0usize, 0u64);
        let (mut plan_us, mut corner_us, mut plans) = (0f64, 0f64, Vec::new());
        let mut slowest = 0f64;
        for &[x, z] in &places {
            who_n += 40;
            let who = new_id(&t, who_n);
            let build = replica::kinds::sizes::Build { height_mm: height, ..replica::kinds::sizes::Build::STANDARD };
            let frame = Frame { node: ground, slot: None };
            let at = Vec3::new(x * 1000, 0, z * 1000);
            let Ok(mut body) = t.surfaces[&ground].place_built(who, frame, at, Quat::IDENTITY, build) else {
                writeln!(out, "{height} {x} {z} no-place").unwrap();
                continue;
            };
            n += 1;
            let mut least = f64::MAX;
            let mut planned = t.plan(&body, floor, foot);
            for _ in 0..3 {
                let t0 = std::time::Instant::now();
                planned = t.plan(&body, floor, foot);
                least = least.min(t0.elapsed().as_secs_f64() * 1e6);
            }
            plan_us += least;
            plans.push(least);
            let to = match planned {
                Ok(legs) => legs[0].to,
                Err(e) => {
                    writeln!(out, "{height} {x} {z} no-plan {} {}", e.name, e.detail).unwrap();
                    continue;
                }
            };
            t.spent.set(Spent::default());
            let (mut hash, mut way, mut still, mut refused, mut end) = (0xcbf2_9ce4_8422_2325u64, 0usize, 0, 0, "late".to_owned());
            let mut mix = |v: i64| hash = (hash ^ v as u64).wrapping_mul(0x100_0000_01b3).rotate_left(17);
            for _ in 0..8_000 {
                let p = [body.pose.position.x, body.pose.position.z];
                let v = t.view();
                let t0 = std::time::Instant::now();
                let aim = v.corner(&body, to);
                let took = t0.elapsed().as_secs_f64() * 1e6;
                corner_us += took;
                slowest = slowest.max(took);
                let aim = match aim {
                    Ok(a) => a,
                    Err(e) => {
                        end = format!("aim {} {}", e.name, e.detail);
                        break;
                    }
                };
                let (dx, dz) = (aim[0] - p[0], aim[1] - p[1]);
                let d = (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt() as i64;
                if d == 0 && dist2_xz(p, [to.x, to.z]) == 0 {
                    end = "there".into();
                    break;
                }
                let v2 = d.min(70_000);
                let step = if d == 0 { [0, 0] } else { [dx * v2 / d * 20, dz * v2 / d * 20] };
                match Controller::probe(&v.surfaces()[&ground], &body, walk(step), 50_000, 0) {
                    Ok(b) => body = b,
                    Err(e) => {
                        refused += 1;
                        if refused == 1 {
                            end = format!("late, a step {}", e.name);
                        }
                    }
                }
                way += 1;
                let q = body.pose.position;
                [q.x, q.y, q.z, aim[0], aim[1]].map(&mut mix);
                still = if dist2_xz([q.x, q.z], p) < 1_000_000 { still + 1 } else { 0 };
                if still > 200 {
                    end = "stuck".into();
                    break;
                }
            }
            let s = t.spent.get();
            there += u32::from(end == "there");
            steps += way;
            searches += s.searches;
            let at = [body.pose.position.x / 1000, body.pose.position.z / 1000];
            writeln!(out, "{height} {x} {z} {end} at {at:?} steps {way} refused {refused} hash {hash:016x} corners {} clears {} searches {} lines {} {} {} {} {}",
                s.corners, s.clears, s.searches, s.lines_new, s.lines_off, s.lines_end, s.lines_blocked, s.lines_by_route).unwrap();
        }
        plans.sort_by(f64::total_cmp);
        let at = |q: usize| plans[(plans.len() - 1) * q / 100];
        println!(
            "WAYS {height} mm: {n} places, {there} there, {steps} steps, {searches} searches; a plan {:.1} µs mean, {:.1} median, {:.1} p95, {:.1} most; the aims {:.3} µs a step, {:.0} µs the slowest",
            plan_us / f64::from(n), at(50), at(95), at(100), corner_us / steps as f64, slowest
        );
    }
}

/// Trial only (#9691): plans from ten places to every dry place 7 m apart on Eden, for bodies of 1.75 and 1.9 m: what a
/// plan costs, the first time and again, and how the tall one's refusals compare with the other's.
#[test]
#[ignore = "trial"]
fn trial_9691_plans() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut t = town_of(&text);
    let ground = t.ground;
    let frame = Frame { node: ground, slot: None };
    let starts = [
        [6_000, -81_500], [0, 0], [-12_000, -100_000], [3_500, -80_000], [23_000, -41_000],
        [-93_000, -140_000], [89_000, 28_000], [-51_000, -98_000], [60_000, -60_000], [12_000, -66_000],
    ];
    let mut goals = Vec::new();
    for x in (-100_000..101_000).step_by(7_000) {
        for z in (-140_000..41_000).step_by(7_000) {
            goals.push(Vec3::new(x * 1000, 0, z * 1000));
        }
    }
    let mut who_n = 90_000u64;
    let mut found: Vec<Vec<Option<bool>>> = Vec::new();
    for height in [1_750, 1_900] {
        let build = replica::kinds::sizes::Build { height_mm: height, ..replica::kinds::sizes::Build::STANDARD };
        let (mut first, mut again, mut no) = (Vec::new(), Vec::new(), Vec::new());
        let mut names: std::collections::BTreeMap<String, u32> = Default::default();
        let mut got = Vec::new();
        for s in starts {
            who_n += 40;
            let at = Vec3::new(s[0] * 1000, 0, s[1] * 1000);
            let Ok(body) = t.surfaces[&ground].place_built(new_id(&t, who_n), frame, at, Quat::IDENTITY, build) else {
                println!("PLANS {height} mm: no place at {s:?}");
                got.extend(goals.iter().map(|_| None));
                continue;
            };
            for &goal in &goals {
                // The goal is a dry place for a body of the usual height.
                if t.surfaces[&ground].place(new_id(&t, 89_000), frame, goal, Quat::IDENTITY).is_err() {
                    got.push(None);
                    continue;
                }
                let mut took = [0f64; 3];
                let mut end = None;
                for k in &mut took {
                    let t0 = std::time::Instant::now();
                    let r = t.plan(&body, ground, goal);
                    *k = t0.elapsed().as_secs_f64() * 1e6;
                    end = Some(r);
                }
                let least = took[1].min(took[2]);
                let r = end.unwrap();
                let what = (s, [goal.x / 1000, goal.z / 1000]);
                first.push((took[0], what));
                again.push((least, what));
                if let Err(e) = &r {
                    no.push((least, what));
                    *names.entry(format!("{} {}", e.name, e.detail)).or_default() += 1;
                }
                got.push(Some(r.is_ok()));
            }
        }
        for (name, mut v) in [("the first time", first), ("again", again), ("refused", no)] {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            if v.is_empty() {
                continue;
            }
            let at = |q: usize| v[(v.len() - 1) * q / 1000].0;
            println!(
                "PLANS {height} mm, {name}: {} plans, mean {:.0} µs, median {:.0}, p95 {:.0}, p99 {:.0}, most {:.0}; over 10 ms: {}; the slowest {:?}",
                v.len(), v.iter().map(|x| x.0).sum::<f64>() / v.len() as f64, at(500), at(950), at(990), at(1000),
                v.iter().filter(|x| x.0 > 10_000.0).count(), v.iter().rev().take(4).collect::<Vec<_>>()
            );
        }
        for (name, n) in names {
            println!("PLANS {height} mm: {n} x {name}");
        }
        found.push(got);
    }
    let (mut both, mut only, mut under) = (0, 0, 0);
    let mut some = Vec::new();
    for (k, (a, b)) in found[0].iter().zip(&found[1]).enumerate() {
        match (a, b) {
            (Some(true), Some(true)) => both += 1,
            (Some(true), Some(false)) => {
                let (s, goal) = (starts[k / goals.len()], goals[k % goals.len()]);
                let who = new_id(&t, 89_001);
                let tall = replica::kinds::sizes::Build { height_mm: 1_900, ..replica::kinds::sizes::Build::STANDARD };
                // Its own goal is under something too low: no way can end there.
                if t.surfaces[&ground].place_built(who, frame, goal, Quat::IDENTITY, tall).is_err() {
                    under += 1;
                } else {
                    only += 1;
                    some.push((s, [goal.x / 1000, goal.z / 1000]));
                }
            }
            _ => {}
        }
    }
    println!("PLANS both find a way: {both}; the tall one refused, its goal under something low: {under}; refused though it may stand there: {only} {:?}", &some[..some.len().min(30)]);
}

/// Trial only (#9691): walks, not plans alone, from ten places to every dry place 7 m apart on Eden, one line each.
#[test]
#[ignore = "trial"]
fn trial_9691_outdoor() {
    use std::io::Write as _;
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(std::env::var("OUTDOOR_OUT").unwrap()).unwrap());
    let mut t = town_of(&text);
    let ground = t.ground;
    let frame = Frame { node: ground, slot: None };
    let starts = [
        [6_000, -81_500], [0, 0], [-12_000, -100_000], [3_500, -80_000], [23_000, -41_000],
        [-93_000, -140_000], [89_000, 28_000], [-51_000, -98_000], [60_000, -60_000], [12_000, -66_000],
    ];
    let mut goals = Vec::new();
    for x in (-100_000..101_000).step_by(7_000) {
        for z in (-140_000..41_000).step_by(7_000) {
            let goal = Vec3::new(x * 1000, 0, z * 1000);
            if t.surfaces[&ground].place(new_id(&t, 89_000), frame, goal, Quat::IDENTITY).is_ok() {
                goals.push(goal);
            }
        }
    }
    let mut who_n = 90_000u64;
    for height in [1_750, 1_900] {
        let build = replica::kinds::sizes::Build { height_mm: height, ..replica::kinds::sizes::Build::STANDARD };
        for s in starts {
            for &goal in &goals {
                who_n += 40;
                let at = Vec3::new(s[0] * 1000, 0, s[1] * 1000);
                let mut body = t.surfaces[&ground].place_built(new_id(&t, who_n), frame, at, Quat::IDENTITY, build).expect("a start");
                let what = format!("{height} {} {} {} {}", s[0], s[1], goal.x / 1000, goal.z / 1000);
                let to = match t.plan(&body, ground, goal) {
                    Ok(legs) if legs.len() == 1 => legs[0].to,
                    Ok(legs) => {
                        writeln!(out, "{what} legs-{} steps 0", legs.len()).unwrap();
                        continue;
                    }
                    Err(e) => {
                        writeln!(out, "{what} no-plan steps 0 {} {}", e.name, e.detail).unwrap();
                        continue;
                    }
                };
                let (mut way, mut still, mut end, mut why) = (0usize, 0, "late", String::new());
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                for _ in 0..9_000 {
                    let p = [body.pose.position.x, body.pose.position.z];
                    let v = t.view();
                    let aim = match v.corner(&body, to) {
                        Ok(a) => a,
                        Err(e) => {
                            (end, why) = ("aim-refused", format!("{} {}", e.name, e.detail));
                            break;
                        }
                    };
                    let (dx, dz) = (aim[0] - p[0], aim[1] - p[1]);
                    let d = (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt() as i64;
                    if d == 0 && dist2_xz(p, [to.x, to.z]) == 0 {
                        end = "there";
                        break;
                    }
                    let v2 = d.min(70_000);
                    let step = if d == 0 { [0, 0] } else { [dx * v2 / d * 20, dz * v2 / d * 20] };
                    match Controller::probe(&v.surfaces()[&ground], &body, walk(step), 50_000, 0) {
                        Ok(b) => body = b,
                        Err(e) => why = format!("{} {}", e.name, e.detail),
                    }
                    let q = body.pose.position;
                    for n in [q.x, q.y, q.z] {
                        hash = (hash ^ n as u64).wrapping_mul(0x100_0000_01b3).rotate_left(17);
                    }
                    still = if dist2_xz([q.x, q.z], p) < 1_000_000 { still + 1 } else { 0 };
                    if still > 60 {
                        end = "held";
                        break;
                    }
                    way += 1;
                }
                let at = [body.pose.position.x / 1000, body.pose.position.z / 1000];
                writeln!(out, "{what} {end} steps {way} at {at:?} hash {hash:016x} {why}").unwrap();
            }
        }
    }
}
