
/// Trial only (#9691): the least room over each passage's line, for every building of a world: the lowest underside of
/// a solid of the building over a point of the line, less the line's height there.
#[test]
#[ignore = "trial"]
fn trial_9691_passages() {
    use sim::ground::HUMAN_RADIUS;
    use sim::links::Building;
    let inside = |ring: &[[i64; 2]; 4], x: i64, z: i64| {
        let side = |a: [i64; 2], b: [i64; 2]| {
            i128::from(b[0] - a[0]) * i128::from(z - a[1]) - i128::from(b[1] - a[1]) * i128::from(x - a[0])
        };
        let s: Vec<i128> = (0..4).map(|i| side(ring[i], ring[(i + 1) % 4])).collect();
        s.iter().all(|v| *v >= 0) || s.iter().all(|v| *v <= 0)
    };
    for path in std::env::var("FACTS").unwrap().split_whitespace() {
        let world = path.rsplit('/').next().unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        let im = match import_eden::load(&text) {
            Ok(im) => im,
            Err(e) => { println!("WORLD {world}: not loaded: {e:?}"); continue; }
        };
        let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
        let header = import_eden::header(root, &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let t = match sim::walk::town::Town::new(im.tree, ground, sim::links::Doors::new(header, im.rules, next)) {
            Ok(t) => t,
            Err(e) => { println!("WORLD {world}: no town: {e:?}"); continue; }
        };
        let (mut n, mut open) = (0, 0);
        let mut low: Vec<(i64, String)> = Vec::new();
        for b in &t.buildings {
            let Some(h) = t.tree.handle(b.thing) else { continue };
            let Ok(ends) = Building::read_by_ends(&t.tree, b.thing, None, HUMAN_RADIUS) else { continue };
            let Ok(all) = solids_under(&t.tree, h, h) else { continue };
            for l in ends.links.iter().filter(|l| l.blocked.is_none() && !l.line.is_empty()) {
                n += 1;
                let mut least: Option<(i64, Vec3)> = None;
                for w in l.line.windows(2) {
                    let long = (w[1].x - w[0].x).abs().max((w[1].z - w[0].z).abs()).max((w[1].y - w[0].y).abs());
                    let steps = (long / 25_000).max(1);
                    for k in 0..=steps {
                        let at = |a: i64, b: i64| a + (b - a) * k / steps;
                        let p = Vec3::new(at(w[0].x, w[1].x), at(w[0].y, w[1].y), at(w[0].z, w[1].z));
                        for s in all.iter().filter(|s| s.y0 > p.y + 1_000_000) {
                            if inside(&s.ring, p.x, p.z) && least.is_none_or(|(d, _)| s.y0 - p.y < d) {
                                least = Some((s.y0 - p.y, p));
                            }
                        }
                    }
                }
                match least {
                    None => open += 1,
                    Some((d, p)) if d < 2_600_000 => low.push((d / 1000, format!("{:?} of {} at {:?}", l.kind, label(&t.tree, h), mm(p)))),
                    Some(_) => {}
                }
            }
        }
        low.sort();
        println!("WORLD {world}: {n} passages, {open} with nothing overhead, {} with less than 2.6 m", low.len());
        let mut by: BTreeMap<i64, usize> = BTreeMap::new();
        for (d, _) in &low { *by.entry(d / 50 * 50).or_default() += 1; }
        println!("ROOM {world}: by 50 mm {by:?}");
        for (d, what) in low.iter().take(40) { println!("LOW {world}: {d} mm: {what}"); }
    }
}
