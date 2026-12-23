
/// TRIAL: what taking the last room off a floor costs in Eden, by the floor's height.
#[test]
#[ignore = "needs Eden's facts"]
fn trial_last_room_off_in_eden() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let at = Vec3::new((x + 4) * M, 0, (z + 4) * M);
    for y in [150, 400] {
        let p = low_platform(&t, at, (2000, 2000), y, 200);
        apply(&mut t, &p);
        let (floor, room) = (new_id(&t, 201), new_id(&t, 202));
        for off in [true, false] {
            let p = room_change(&t, room, floor, (2000, 2000), off);
            let mut ms: Vec<f64> = (0..5).map(|_| rebuilt(&t, &p).1).collect();
            ms.sort_by(f64::total_cmp);
            let (r, _) = rebuilt(&t, &p);
            println!("ROOM y {y} off {off}: median {:.1} ms, most {:.1}; whole {} ({:?}), classes whole {:?}, ground {}", ms[2], ms[4], r.whole(), r.why, r.whole_classes(), r.touched.contains(&t.ground));
            apply(&mut t, &p);
        }
        let node = new_id(&t, 200);
        let p = part_on(&t, node, vec![Change::Remove { node }]);
        apply(&mut t, &p);
    }
}
