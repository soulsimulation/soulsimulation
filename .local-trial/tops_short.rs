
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
    let carried: Vec<String> = sizes.iter().filter(|(k, s)| s.carried && (*k == "eden:coffee_mug" || *k == "eden:book")).map(|(k, _)| k.clone()).collect();
    println!("LIST {carried:?}");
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
        let mut took: [Vec<u128>; 2] = [Vec::new(), Vec::new()];
        let mut refused: Vec<u128> = Vec::new();
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for k in &carried {
            let entry = Value::Text(Name::new(k).unwrap());
            let (kind, g) = (e.names[4].clone(), e.ground);
            let t = e.create_with(kind, g, Vec3::ZERO, g, BTreeMap::from([(F_BORROWS, entry)]));
            e.take(holder, t);
            // Twelve tops of each kind for a mug and a book; one of each kind for the rest.
            let every = k == "eden:coffee_mug" || k == "eden:book";
            let (mut last, mut of, mut asked) = ("", 0, Vec::new());
            for (name, top) in &tops {
                of = if last == name { of + 1 } else { 0 };
                last = name;
                if of < if every { 12 } else { 1 } { asked.push((name, *top)); }
            }
            let (_, at) = e.bodies();
            let (soul, hd, reach, at_now) = (e.souls[&holder], e.header(), e.reach_of(holder), e.at);
            let mut rules = e.town.doors.rules.clone();
            let mut both: Vec<Vec<(u128, Result<Vec3, &'static str>)>> = Vec::new();
            for with in [false, true] {
                rules.sizes = if with { sizes.clone() } else { BTreeMap::new() };
                let none = |_: &Name| None;
                let mint = &mut e.mint;
                let (rules, asked, at, hd) = (&rules, &asked, &at, &hd);
                let reach = reach.clone();
                both.push(e.town.with_ground(|tree, ground| {
                    let mut w = World { tree, rules, ground, sized: None, outlines: &none, header: hd, mint };
                    asked.iter().map(|(_, top)| {
                        let ask = Ask { soul, body: holder, what: What::Held(t), word: Word::On, anchor: Some(*top), facing: Facing::AsItWas, bodies: at, reach: reach.clone() };
                        let began = Instant::now();
                        let r = plan(&mut w, &ask, at_now);
                        let us = began.elapsed().as_micros();
                        (us, r.map(|sd| super::super::root_of(tree, sd.chosen.parent).unwrap().point(sd.chosen.pose.position).unwrap()).map_err(|r| r.name))
                    }).collect()
                }));
            }
            for n in 0..2 {
                let mut v: Vec<u128> = both[n].iter().map(|(us, _)| *us).collect();
                v.sort_unstable();
                println!("TIME {world} {k} sizes {}: {} asked, median {} us, 99 of 100 {} us", n == 1, v.len(), v[v.len() / 2], v[v.len() * 99 / 100]);
            }
            for (n, (name, top)) in asked.iter().enumerate() {
                let got = [&both[0][n], &both[1][n]];
                for (w, g) in got.iter().enumerate() { took[w].push(g.0); }
                if got[1].1.is_err() && got[0].1.is_ok() { refused.push(got[1].0); }
                let what = match (&got[0].1, &got[1].1) {
                    (Err(_), Err(_)) => "refused both",
                    (Ok(a), Ok(b)) if a == b => "same",
                    (Ok(a), Ok(b)) if a.y == b.y => "moved on the level",
                    (Ok(_), Ok(_)) => "another height",
                    (Ok(_), Err(_)) => "REFUSED NOW",
                    (Err(_), Ok(_)) => "taken now",
                };
                *count.entry(what).or_default() += 1;
                if what == "REFUSED NOW" || what == "another height" || (what == "moved on the level" && k == "eden:coffee_mug") {
                    println!("ROW {world}|{what}|{name}|{}|{k}|{:?}|{:?}", show(*top), got[0].1, got[1].1);
                }
            }
            // Out of the world's way: the next is asked with this one gone far under.
            let away = e.town.tree.handle(t).is_some();
            assert!(away);
            e.town.doors.rules.sizes = BTreeMap::new();
            e.set_down(holder, What::Held(t), Word::Here, None, Facing::AsItWas).unwrap_or_else(|r| panic!("{k}: {}: {}", r.name, r.detail));
        }
        println!("LIST {world}: {count:?}");
        refused.sort_unstable();
        println!("TIME {world} refused only now: {} asked, median {:?} us, most {:?} us", refused.len(), refused.get(refused.len() / 2), refused.last());
        for (n, v) in took.iter_mut().enumerate() {
            v.sort_unstable();
            println!("TIME {world} sizes {}: median {} us, 99 of 100 {} us, most {} us, mean {} us", n == 1, v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1], v.iter().sum::<u128>() / v.len() as u128);
        }
        // How many mugs each kind of top takes till it is full, up to 12.
        let mut seen = std::collections::BTreeSet::new();
        let mut fulls = 0;
        for (name, top) in &tops {
            if !seen.insert(name.clone()) { continue; }
            if !["table", "desk", "shelf", "counter", "bench", "bar", "crate"].iter().any(|n| name.contains(n)) { continue; }
            fulls += 1;
            if fulls > 10 { break; }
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
