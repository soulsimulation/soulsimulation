
/// Trial only (#8061): bodies no higher than 1.8 m walk the same steps, at the same cost, with the mend and without.
#[test]
#[ignore = "trial"]
fn trial_8061_same_for_standard_bodies() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let ladder = import_eden::load(&text).unwrap().nodes["e_4f1db926"];
    let mut t = town_of(&text);
    let ground = t.ground;
    let (floor, foot, _) = t
        .view()
        .on_floor(ladder, Vec3::new(0, 0, 650_000))
        .expect("the ladder's foot on a floor");
    let (mut n, mut steps) = (0u64, 0usize);
    for height in [1_500, 1_750, 1_800] {
        for x in (-100..101).step_by(10) {
            for z in (-140..41).step_by(10) {
                let mut runs = Vec::new();
                for trial in [false, true] {
                    super::TRIAL.with(|t| t.set(trial));
                    // A new body each time: a kept line would be the first run's.
                    let who = new_id(&t, 9000 + 40 * n + 20 * u64::from(trial));
                    let build = replica::kinds::sizes::Build {
                        height_mm: height,
                        ..replica::kinds::sizes::Build::STANDARD
                    };
                    let frame = Frame {
                        node: ground,
                        slot: None,
                    };
                    let at = Vec3::new(x * M, 0, z * M);
                    let Ok(mut body) = t.surfaces[&ground].place_built(who, frame, at, Quat::IDENTITY, build) else {
                        continue;
                    };
                    let Ok(legs) = t.plan(&body, floor, foot) else {
                        continue;
                    };
                    let to = legs[0].to;
                    t.spent.set(Spent::default());
                    let mut way = Vec::new();
                    for _ in 0..8_000 {
                        let p = [body.pose.position.x, body.pose.position.z];
                        let v = t.view();
                        let aim = v.corner(&body, to).expect("an aim");
                        let (dx, dz) = (aim[0] - p[0], aim[1] - p[1]);
                        let d = (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt() as i64;
                        if d == 0 && dist2_xz(p, [to.x, to.z]) == 0 {
                            break;
                        }
                        let v2 = d.min(70_000);
                        let step = if d == 0 { [0, 0] } else { [dx * v2 / d * 20, dz * v2 / d * 20] };
                        body = Controller::probe(&v.surfaces()[&ground], &body, walk(step), 50_000, 0).expect("a step");
                        way.push((body.pose.position, aim));
                    }
                    let mut spent = t.spent.get();
                    (spent.corner_ns, spent.clear_ns, spent.search_ns) = (0, 0, 0);
                    runs.push((way, spent));
                }
                if let [a, b] = &runs[..] {
                    n += 1;
                    steps += a.0.len();
                    assert_eq!(a.1, b.1, "{height} mm from {x}, {z}: the cost");
                    assert!(a.0 == b.0, "{height} mm from {x}, {z}: the steps");
                }
            }
        }
    }
    super::TRIAL.with(|t| t.set(false));
    println!("SAME: {n} walks, {steps} steps, each the same place, aim, searches and looks with the mend and without");
}
