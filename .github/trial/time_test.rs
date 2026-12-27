
#[test]
#[ignore = "times an edit"]
#[allow(clippy::disallowed_methods)]
fn i11437_time() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = (16, -88);
    let land = |px: i64, pz: i64| {
        let out = 400 * ((px - x).abs() - 18).max((pz - z).abs() - 18).max(0);
        let floor = -5_000 + 100 * (pz - z).clamp(-18, 18);
        (floor + out).min(0)
    };
    for (what, over) in [("lying", 0i64), ("1 m over the ground", 1_000)] {
        let mut t = town_of(&with_terrain(&w.text, &land));
        t.prepare_classes(CLASSES).unwrap();
        let at = |i: i64, j: i64, by: i64| {
            let (dx, dz) = (i * 2_800 - 12_600 + by, j * 1_500 - 14_250);
            Vec3::new(x * M + dx * 1000, (-5_000 + dz / 10 + over) * 1000, z * M + dz * 1000)
        };
        let mut n = 0;
        for j in 0..20 {
            let mut set = Vec::new();
            for i in 0..10 {
                set.push(Change::Create {
                    node: new_id(&t, 2_000 + n),
                    kind: box_kind(&t),
                    pose: on_ground(&t, at(i, j, 0)),
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([(
                        F_SOLIDS,
                        Value::Array(vec![row(&[0, 0, 1_200, 45, 0, 0, 89, 1, 0])]),
                    )]),
                });
                n += 1;
            }
            let p = part(&t, set);
            apply(&mut t, &p);
        }
        let mut ms = Vec::new();
        for k in 0..60 {
            let (i, j) = (k % 10, (k * 7) % 20);
            let p = put_at(&t, new_id(&t, 2_000 + (j * 10 + i) as u64), on_ground(&t, at(i, j, 40 + k)));
            let (whole, why, m) = apply(&mut t, &p);
            assert!(!whole, "{why:?}");
            ms.push(m);
        }
        ms.sort_by(f64::total_cmp);
        println!("TIME 200 posts {what}: one moved, ms: middle {:.2}, 9 in 10 {:.2}, most {:.2}", ms[30], ms[54], ms[59]);
    }
}
