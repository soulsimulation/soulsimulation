
/// TRIAL: what a small thing set down on a floor inside a building costs, where roomless floors stand about it.
#[test]
#[ignore = "needs Eden's facts"]
fn trial_small_things_on_edens_floors() {
    use crate::ground::scene::{looks_about, may_fill};
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let gh = t.tree.handle(t.ground).unwrap();
    fn floors(tree: &Tree, h: replica::tree::Handle, out: &mut Vec<replica::tree::Handle>) {
        if plain(tree.node(h).unwrap().kind().as_str()) == FLOOR {
            out.push(h);
            return;
        }
        for &c in tree.children(h).unwrap_or(&[]) {
            floors(tree, c, out);
        }
    }
    let kids: Vec<_> = t.tree.children(gh).unwrap().to_vec();
    let near = |a: [i64; 4], b: [i64; 4]| {
        let d = 2 * 1_020_000;
        a[0] - d <= b[2] && b[0] <= a[2] + d && a[1] - d <= b[3] && b[1] <= a[3] + d
    };
    let all: Vec<_> = kids
        .iter()
        .map(|&k| {
            let mut f = Vec::new();
            floors(&t.tree, k, &mut f);
            let open = f.iter().any(|&f| looks_about(&t.tree, f, gh));
            (k, may_fill(&t.tree, gh, k), f, open)
        })
        .collect();
    let mut places = Vec::new();
    for (k, b, f, open) in &all {
        let about = all.iter().filter(|(o, c, _, open)| o != k && *open && near(*c, *b)).count();
        for &f in f {
            let n = t.tree.node(f).unwrap();
            let roomed = t.tree.children(f).unwrap_or(&[]).iter().any(|&c| plain(t.tree.node(c).unwrap().kind().as_str()) == ROOM);
            let Some(Value::Array(s)) = n.fields().get(&F_SURFACES) else { continue };
            let Some(Value::Array(s)) = s.first() else { continue };
            let [y, Value::Array(ring)] = &s[..] else { continue };
            let n_of = |v: &Value| match v { Value::Uint(u) => *u as i64, Value::Nint(n) => -1 - *n as i64, _ => 0 };
            let (mut x, mut z) = (0, 0);
            for p in ring {
                let Value::Array(p) = p else { continue };
                x += n_of(&p[0]);
                z += n_of(&p[1]);
            }
            let m = ring.len().max(1) as i64;
            if about > 0 {
                places.push((about, n.id(), roomed, *open, Vec3::new(x / m * 1000, n_of(y) * 1000, z / m * 1000)));
            }
        }
    }
    places.sort_by_key(|p| (std::cmp::Reverse(p.0), p.1));
    let total = places.len();
    // The thirty with the most such neighbours, and thirty more spread over the rest.
    let rest = places.split_off(30.min(total));
    let step = (rest.len() / 30).max(1);
    places.extend(rest.into_iter().step_by(step).take(30));
    println!("PLACES {total} floors with such neighbours; {} taken", places.len());
    let kind = box_kind(&t);
    let check = std::env::var("THINGS_CHECK").is_ok();
    for (i, (about, floor, roomed, open, at)) in places.into_iter().enumerate() {
        let node = new_id(&t, 900_000 + i as u64);
        let p = part_on(
            &t,
            floor,
            vec![Change::Create {
                node,
                kind: kind.clone(),
                pose: Pose { position: at, ..under(floor) },
                audience: Audience::Everyone,
                fields: BTreeMap::from([(F_SOLIDS, Value::Array(vec![row(&[0, 0, 150, 150, 0, 0, 300, 1, 0])]))]),
            }],
        );
        let mut best = f64::MAX;
        for _ in 0..3 {
            best = best.min(rebuilt(&t, &p).1);
        }
        let (r, _) = rebuilt(&t, &p);
        let whole = r.whole();
        let ground = r.touched.contains(&t.ground);
        let mut u = t.copy().unwrap();
        let t0 = Instant::now();
        u.install(r, &p).unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
        let put = t0.elapsed().as_secs_f64() * 1e3;
        println!("THING {i} about {about} roomed {roomed} own {open} whole {whole} ground {ground} rebuilt {best:.2} install {put:.2}");
        if check && i % 12 == 0 {
            let mut w = whole_of(&u);
            let d = differences(&mut u, &mut w, 40);
            println!("CHECK {i}: {d:?}");
            assert!(d.is_empty());
        }
    }
}
