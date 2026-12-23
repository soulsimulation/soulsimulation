
// Trial only: every top of a template's world, every carried kind, as it is planned with no sizes and with them.
#[test]
#[ignore = "trial"]
fn tops_list() {
    use import_eden::json::{Json, parse};
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "json") { out.push(p) }
        }
    }
    let mut files = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds"), &mut files);
    let mut sizes = BTreeMap::new();
    for f in files {
        let e = replica::rules::json::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
        if let Some(k) = e.get("kind").and_then(|k| k.str()) { sizes.insert(plain(k).to_owned(), Sizes::of(&e)); }
    }
    let _ = parse as fn(&str) -> Result<Json, String>;
    let carried: Vec<String> = sizes.iter().filter(|(_, s)| s.carried).map(|(k, _)| k.clone()).collect();
    println!("LIST {} carried", carried.len());
    for path in std::env::var("WORLDS").unwrap().split(',') {
        let world = path.rsplit('/').next().unwrap().split('.').next().unwrap().to_owned();
        let mut e = eden_of(&std::fs::read_to_string(path).unwrap());
        e.live = true;
        let mut tops = Vec::new();
        let mut stack = vec![e.town.tree.root()];
        let mut nodes = 0;
        while let Some(h) = stack.pop() {
            let Some(n) = e.town.tree.node(h) else { continue };
            nodes += 1;
            stack.extend(e.town.tree.children(h).unwrap_or(&[]).iter().copied());
            let thing = e.town.doors.rules.kinds.get(n.kind().as_str()).is_some_and(|k| k.owner == "thing");
            if thing && n.slot().is_none() && !super::super::boxes(&e.town.tree, h).is_empty() { tops.push((plain(n.kind().as_str()).to_owned(), n.id())); }
        }
        tops.sort();
        println!("LIST {world}: {nodes} nodes, {} tops", tops.len());
        let holder = e.on_ground(if world.starts_with("eden") { Vec3::new(1_500_000, 0, 18_500_000) } else { Vec3::ZERO });
        let mut took = [Vec::new(), Vec::new()];
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for k in &carried {
            let entry = Value::Text(Name::new(k).unwrap());
            let (kind, g) = (e.names[4].clone(), e.ground);
            let t = e.create_with(kind, g, Vec3::ZERO, g, BTreeMap::from([(F_BORROWS, entry)]));
            e.take(holder, t);
            // Every top for a mug and a book; one top of each kind for the rest.
            let every = k == "eden:coffee_mug" || k == "eden:book";
            let mut last = "";
            let mut of = 0;
            for (name, top) in &tops {
                of = if last == name { of + 1 } else { 0 };
                last = name;
                if of >= if every { 12 } else { 1 } { continue; }
                let mut got = Vec::new();
                for with in [false, true] {
                    e.town.doors.rules.sizes = if with { sizes.clone() } else { BTreeMap::new() };
                    let began = Instant::now();
                    let r = e.plan(holder, What::Held(t), Word::On, Some(*top), Facing::AsItWas);
                    took[usize::from(with)].push(began.elapsed().as_micros());
                    got.push(r.map(|(sd, _)| e.pos(sd.chosen.parent).plus(sd.chosen.pose.position).unwrap()).map_err(|r| r.name));
                }
                let what = match (&got[0], &got[1]) {
                    (Err(_), Err(_)) => "refused both",
                    (Ok(a), Ok(b)) if a == b => "same",
                    (Ok(a), Ok(b)) if a.y == b.y => "moved on the level",
                    (Ok(_), Ok(_)) => "another height",
                    (Ok(_), Err(_)) => "REFUSED NOW",
                    (Err(_), Ok(_)) => "taken now",
                };
                *count.entry(what).or_default() += 1;
                if what == "REFUSED NOW" || what == "another height" || (what == "moved on the level" && k == "eden:coffee_mug") {
                    println!("ROW {world}|{what}|{name}|{}|{k}|{:?}|{:?}", show(*top), got[0], got[1]);
                }
            }
            if every { for (n, v) in took.iter().enumerate() { let mut v = v.clone(); v.sort_unstable(); println!("TIME {world} to {k} sizes {}: median {} us, most {} us", n == 1, v[v.len() / 2], v[v.len() - 1]); } }
            // Out of the world's way: the next is asked with this one gone far under.
            let away = e.town.tree.handle(t).is_some();
            assert!(away);
            e.town.doors.rules.sizes = BTreeMap::new();
            e.set_down(holder, What::Held(t), Word::Here, None, Facing::AsItWas).unwrap_or_else(|r| panic!("{k}: {}: {}", r.name, r.detail));
        }
        println!("LIST {world}: {count:?}");
        for (n, v) in took.iter_mut().enumerate() {
            v.sort_unstable();
            println!("TIME {world} sizes {}: median {} us, 99 of 100 {} us, most {} us, mean {} us", n == 1, v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1], v.iter().sum::<u128>() / v.len() as u128);
        }
        // How many mugs each kind of top takes till it is full, up to 12.
        let mut seen = std::collections::BTreeSet::new();
        for (name, top) in &tops {
            if !seen.insert(name.clone()) { continue; }
            e.town.doors.rules.sizes = sizes.clone();
            let mut n = 0;
            let end = loop {
                let entry = Value::Text(Name::new("eden:coffee_mug").unwrap());
                let (kind, g) = (e.names[4].clone(), e.ground);
                let t = e.create_with(kind, g, Vec3::ZERO, g, BTreeMap::from([(F_BORROWS, entry)]));
                e.take(holder, t);
                match e.plan(holder, What::Held(t), Word::On, Some(*top), Facing::AsItWas) {
                    Ok((_, p)) if n < 12 => { e.commit(p); n += 1; }
                    r => {
                        e.set_down(holder, What::Held(t), Word::Here, None, Facing::AsItWas).expect("here");
                        break r.err().map(|r| r.detail);
                    }
                }
            };
            println!("FULL {world}|{name}|{n}|{end:?}");
        }
    }
}
