
/// N30 probe: what the search comes to from many places, and whether the engine's own check then finds the way free.
#[test]
#[allow(clippy::disallowed_methods)]
fn n30_counts() {
    let mm = |x: i64, z: i64, a: i64, b: i64| solid(x * 1_000, z * 1_000, a * 1_000, b * 1_000);
    let walls = vec![
        mm(45_000, -300_000, 100, 100),
        mm(25_000, -100_000, 30_000, 200),
        mm(-20_000, -60_000, 4_000, 100),
        mm(-20_000, -68_000, 4_000, 100),
        mm(-24_000, -64_000, 100, 4_000),
        mm(-16_000, -64_000, 100, 4_000),
        mm(-2_100, -50_000, 1_000, 5_000),
        mm(2_100, -50_000, 1_000, 5_000),
    ];
    let make = open_car();
    let far = 345 * M;
    let open = cut_square(far, &walls, None);
    let go = |p: Pose, about: &[Xz], to: Xz, cut: bool| -> (String, usize) {
        let own = beside(p, [0, 0], [850_000, 1_850_000], 0);
        let ground = if cut {
            let all: Vec<Solid> = walls.iter().chain([&own]).cloned().collect();
            Ground { own: vec![own.ring], ..cut_square(far, &all, None) }
        } else {
            open.clone()
        };
        let ground = Ground {
            from: Some((p.at, make.reach() + M)),
            about: about.iter().map(|q| (*q, 300_000)).collect(),
            ..ground
        };
        let mut s = Seek::new(ground.clone(), make.clone(), p, to);
        let found = (0..100_000).find_map(|_| s.go(16)).expect("it ends");
        let what = match found {
            Found::Way(way) => {
                let c = course(&way, &make, |p| ground.height(p), 7 * M).unwrap();
                match ground.first_blocked(&make, &c.load().unwrap(), way[0].yaw) {
                    None => "way".to_owned(),
                    Some((t, p)) => format!("SQUEEZED at {} ms {p:?}", t / 1000),
                }
            }
            Found::Unsure(n) => format!("UNSURE {n:?}"),
            Found::None(n) => format!("NONE {n:?}"),
        };
        (what, s.asked())
    };
    let kind = |w: &str| w.split(' ').next().unwrap().to_owned();
    let mut worst = 0;
    for (k, (at, yaw, out)) in STOPS.into_iter().enumerate() {
        for cut in [false, true] {
            let (w, asked) = go(Pose { at, yaw }, &[out], [330 * M, -330 * M], cut);
            worst = worst.max(asked);
            println!("N30P stop {k} cut {cut} {w} asked {asked}");
        }
    }
    println!("N30P worst of the 62 stops: {worst}");
    // The one place found by the count of the way to town (N8), with nobody, each rider or all four beside it.
    let stands = open_car().stands;
    let outs: [&[usize]; 6] = [&[], &[0], &[1], &[2], &[3], &[0, 1, 2, 3]];
    let places = |p: Pose, o: &[usize], wide: i64| -> Vec<Xz> {
        o.iter().map(|k| put(p.at, axes(p.yaw), [stands[*k][0] * wide / 1_200, stands[*k][1]])).collect()
    };
    let p = Pose { at: [67_648_000, -135_082_000], yaw: 125_437 };
    for o in outs {
        for wide in [1_200, 1_789] {
            for cut in [false, true] {
                let (w, asked) = go(p, &places(p, o, wide), [-300 * M, 300 * M], cut);
                println!("N30P line1 out {o:?} at {wide} cut {cut} {w} asked {asked}");
            }
        }
    }
    let mut d = Dice(5);
    let mut n = std::collections::BTreeMap::<String, usize>::new();
    let (mut most, mut done) = (0, 0);
    let begun = std::time::Instant::now();
    while done < 1_200 && begun.elapsed().as_secs() < 900 {
        let p = Pose { at: [d.roll(-40_000, 70_000) * 1_000, d.roll(-330_000, 30_000) * 1_000], yaw: d.roll(0, 359_999) };
        if !open.clear(&make, p) {
            continue;
        }
        let o = outs[done % 6];
        let about = places(p, o, 1_789);
        let to = [[330 * M, -330 * M], [-300 * M, 300 * M], [20 * M, 22 * M]][done / 6 % 3];
        let (w, asked) = go(p, &about, to, false);
        done += 1;
        most = most.max(asked);
        *n.entry(kind(&w)).or_default() += 1;
        if w != "way" {
            println!("N30P dice {p:?} out {o:?} to {to:?} {w} asked {asked}");
        }
    }
    println!("N30P dice: {done} searches {n:?}, most asked {most}, {} s", begun.elapsed().as_secs());
}
