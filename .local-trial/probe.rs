
#[test]
#[ignore = "trial"]
fn probe_kitchen() {
    let dir = std::env::var("PROBE").unwrap();
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    for f in files {
        let name = f.file_stem().unwrap().to_str().unwrap().to_owned();
        let im = import_eden::load(&std::fs::read_to_string(&f).unwrap()).expect("loads");
        for size in [Size::Small, Size::Standard, Size::Medium, Size::Large] {
            let (ends, eb) = read(&im, size, false);
            let (room, bs) = read(&im, size, true);
            let apart = ends.parts(ALL).iter().zip(&room.parts(ALL)).filter(|(a, b)| a != b).count();
            let count = |v: &[Building], w: &str| v.iter().flat_map(|b| &b.links).filter(|l| told(l) == w).count();
            println!("AT {name} {size:?}: apart {apart}, refused {}, kept {}, offered by ends {}", count(&bs, "link-no-room"), count(&bs, "kept"), eb.iter().flat_map(|b| &b.links).filter(|l| l.blocked.is_none()).count());
            for w in kept_ways(&bs) {
                println!("  KEPT {}", row(&im, &w));
            }
            for b in &bs {
                let def = im.tree.handle(b.thing).and_then(|h| im.tree.node(h)).and_then(|n| match n.fields().get(&F_DEF) { Some(Value::Bytes(d)) => Some(String::from_utf8_lossy(d).into_owned()), _ => None }).unwrap_or_default();
                for l in &b.links {
                    let mm: Vec<[i64; 3]> = l.line.iter().map(|p| [p.x / 1000, p.y / 1000, p.z / 1000]).collect();
                    let told = told(l);
                    let chiba = def.starts_with("mars-fidelity-chiba");
                    let near = chiba && mm.iter().any(|p| p[0] < 3_000 && p[2] < -3_500 && p[1] < 700);
                    if near || told == "kept" || told == "link-no-room" || def.starts_with("mars-fidelity-kitchen") {
                        println!("  LINK {name} {size:?} {def} {:?} {told} {mm:?}", l.kind);
                    }
                }
            }
        }
    }
}
