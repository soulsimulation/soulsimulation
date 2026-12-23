
/// TRIAL: what an edit beside ground cover costs in Eden.
#[test]
#[ignore = "needs Eden's facts"]
fn trial_cost_beside_covers_in_eden() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let scene = crate::ground::scene::Scene::of(&t.tree, t.ground).unwrap();
    let mut covers: Vec<(i64, i64, [i64; 4])> = scene
        .covers
        .iter()
        .map(|c| {
            let of = |i: usize| c.ring.iter().map(move |p| p[i]);
            let b = [of(0).min().unwrap(), of(1).min().unwrap(), of(0).max().unwrap(), of(1).max().unwrap()];
            (b[2] - b[0] + b[3] - b[1], c.y, b)
        })
        .collect();
    covers.sort();
    let points: usize = scene.covers.iter().map(|c| c.ring.len()).sum();
    println!("COST covers {} of {points} points, waters {}", covers.len(), scene.waters.len());
    let time = |t: &Town, p: &Part, what: &str| {
        let mut ms: Vec<f64> = (0..15).map(|_| rebuilt(t, p).1).collect();
        ms.sort_by(f64::total_cmp);
        let (r, _) = rebuilt(t, p);
        let n = r.cut_squares().len();
        println!("COST {what}: median {:.2} ms, least {:.2}, most {:.2}; squares {n}, whole {} ({:?})", ms[7], ms[0], ms[14], r.whole(), r.why);
    };
    let n = covers.len();
    for k in [0, n / 4, n / 2, 3 * n / 4, n - 2, n - 1] {
        let (size, y, b) = covers[k];
        let at = Vec3::new(b[2] + 300_000, y, (b[1] + b[3]) / 2);
        let p = boxes_at(&t, 500, &[(at, 100, 100)]);
        time(&t, &p, &format!("post beside cover {k} ({} m round)", size * 2 / M));
    }
    let (x, z) = clear_row(&t);
    let at = Vec3::new((x + 4) * M, 0, (z + 4) * M);
    let p = boxes_at(&t, 500, &[(at, 100, 100)]);
    time(&t, &p, "post on the clear row");
    for y in [150, 400] {
        let p = low_platform(&t, at, (2000, 2000), y, 200);
        apply(&mut t, &p);
        let p = room_change(&t, new_id(&t, 202), new_id(&t, 201), (2000, 2000), true);
        time(&t, &p, &format!("last room off a floor {y} mm up"));
        let node = new_id(&t, 200);
        let p = part_on(&t, node, vec![Change::Remove { node }]);
        apply(&mut t, &p);
    }
}
