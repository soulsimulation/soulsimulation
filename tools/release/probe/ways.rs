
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
