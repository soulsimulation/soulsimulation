// Trial only: many crews on Eden's ground whose loads find no place, and what that costs the clock.

/// `test:<name>`'s row among the facts' kinds.
fn many_kind(name: &str) -> json::Value {
    let hash = replica::encode::to_hex(&replica::ids::sha256(format!("{name}@1").as_bytes()));
    json::parse(&format!(
        r#"{{"ref":"{name}@1","hash":"{hash}","name":"test:{name}","form":"point"}}"#
    ))
    .unwrap()
}

/// A thing of kind `test:<name>` at x, z (mm), its box `half` by `high`.
fn many_thing(id: &str, name: &str, [x, z]: [i64; 2], half: [i64; 2], high: i64) -> json::Value {
    json::parse(&format!(
        r#"{{"id":"{id}","ref":"{name}@1","def":"{name}@1","parent":null,"pose":[{x},0,{z},0],
        "world":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}",
        "solids":[[0,0,{},{},0,0,{high},5,0]]}}"#,
        half[0], half[1]
    ))
    .unwrap()
}

/// Reads what the world prints until `n` lines start with `prefix` or `secs` are over; how many did.
fn many_lines(s: &Served, prefix: &str, n: usize, secs: u64) -> usize {
    let end = Instant::now() + Duration::from_secs(secs);
    let mut found = 0;
    while found < n {
        let left = end.saturating_duration_since(Instant::now());
        match s.lines.recv_timeout(left) {
            Ok(l) => found += usize::from(l.starts_with(prefix)),
            Err(_) => break,
        }
    }
    found
}

fn many_mark(what: &str, secs: u64) {
    eprintln!("TRIAL mark {what}");
    std::thread::sleep(Duration::from_secs(secs));
}

/// Everybody takes a step to its place `to` (um): a Soul's body is born with its first act.
fn many_born(w: &Seeded, hands: &mut [Hand], to: &dyn Fn(usize) -> Vec3) {
    for (i, h) in hands.iter_mut().enumerate() {
        h.walk_to(w.ground, to(i));
    }
    for (i, h) in hands.iter_mut().enumerate() {
        let got = socket_end(&mut h.s);
        if got.kind != 1 {
            eprintln!("TRIAL Soul {i}'s first step: {got:?}");
        }
    }
    eprintln!("TRIAL {} Souls have taken a step", hands.len());
}

/// Every Soul's body, from one replay of the log.
fn many_bodies(w: &Seeded) -> Vec<Id> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let body = |soul: &Id| {
        let links = t.links_at(*soul);
        let mut of = links.iter().filter(|e| t.ty(e).as_str() == "souls:body-of");
        of.find_map(|e| Some(t.link(e.link)?.1[0])).expect("a body")
    };
    w.souls.iter().map(body).collect()
}

fn many_spots(n: usize) -> Vec<[i64; 2]> {
    let text = std::fs::read_to_string(std::env::var("TRIAL_SPOTS").unwrap()).unwrap();
    json::parse(&text)
        .unwrap()
        .arr()
        .unwrap()
        .iter()
        .take(n)
        .map(|p| {
            let at = |i: usize| match p.arr().unwrap()[i] {
                json::Value::Int(v) => v as i64 * 1000,
                _ => panic!("a whole number"),
            };
            [at(0), at(1)]
        })
        .collect()
}

/// The crews the offers' entries made.
fn many_made(w: &Seeded, offered: &[Vec<u64>]) -> Vec<Id> {
    use replica::effects::{Body, Change};
    let parts = logged(w);
    let one = |entries: &Vec<u64>| {
        let all = parts.iter().flat_map(|p| &p.effects);
        all.filter(|e| entries.contains(&e.envelope.sequence))
            .filter_map(|e| match &e.body {
                Body::Changes(cs) => Some(cs),
                _ => None,
            })
            .flatten()
            .find_map(|c| match &c.change {
                Change::Create { node, kind, .. }
                    if kind.as_str().starts_with("mars:carry_activity@") =>
                {
                    Some(*node)
                }
                _ => None,
            })
            .expect("a crew")
    };
    offered.iter().map(one).collect()
}

fn many_hands(w: &Seeded, socket: &Path) -> Vec<Hand> {
    w.souls.iter().map(|s| Hand::new(socket, w, *s)).collect()
}

#[test]
#[ignore = "trial"]
fn l20_many_loads_that_find_no_place() {
    let n: usize = std::env::var("TRIAL_N").unwrap().parse().unwrap();
    let read = |v: &str| std::fs::read_to_string(std::env::var(v).unwrap()).unwrap();
    let spots = many_spots(n);
    let d = scratch("many");
    let entries = d.join("entries");
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let copied = Command::new("cp").arg("-r").arg(&kinds).arg(&entries).status();
    assert!(copied.unwrap().success());
    std::fs::write(entries.join("crate.json"), crate_entry().to_json()).unwrap();
    // The rail and the walls of `no_room`: a crate held over the rail lies flat and balances nowhere near.
    let boxes = [("rail", [2_500, 1], 300), ("wall", [2_500, 50], 1_500)];
    for (name, half, high) in boxes {
        let entry = box_entry(name, half, high).to_json();
        std::fs::write(entries.join(format!("{name}.json")), entry).unwrap();
    }
    let mut f = json::parse(&read("TRIAL_FACTS")).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        if let ("kinds", json::Value::Arr(a)) = (key.as_str(), &mut *value) {
            a.extend(["crate", "rail", "wall"].map(many_kind));
        }
        if let ("things", json::Value::Arr(a)) = (key.as_str(), value) {
            for (i, [x, z]) in spots.iter().enumerate() {
                a.extend([
                    many_thing(&format!("crate{i}"), "crate", [x - 4_000, *z], [300, 1000], 600),
                    many_thing(&format!("rail{i}"), "rail", [*x, z + 162], [2_500, 1], 300),
                    many_thing(&format!("north{i}"), "wall", [*x, z + 1_800], [2_500, 50], 1_500),
                    many_thing(&format!("south{i}"), "wall", [*x, z - 1_800], [2_500, 50], 1_500),
                ]);
            }
        }
    }
    let text = f.to_json();
    let nodes: BTreeMap<String, Id> = import_eden::load(&text).unwrap().nodes.into_iter().collect();
    let w = seed_entries(&d, &text, 2 * n as u64, (0, 0), Some(&entries));
    // Each pair begins where it takes hold.
    let [back, front] = sim::activity::carry::Load::of(&crate_entry()).unwrap().places();
    let file = w.dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    let (_, json::Value::Arr(rows)) = top.iter_mut().find(|(k, _)| k == "souls").unwrap() else {
        panic!("souls")
    };
    for (i, row) in rows.iter_mut().enumerate() {
        let [x, z] = spots[i / 2];
        let end = (if i % 2 == 0 { front } else { back }) / 1000;
        let json::Value::Arr(r) = row else {
            panic!("a row")
        };
        r[1] = json::Value::Int(i128::from(x - 4_000));
        r[2] = json::Value::Int(i128::from(z + end + 600 * end.signum()));
    }
    std::fs::write(&file, meta.to_json()).unwrap();

    let looks = d.join("looks");
    let envs = [("TRIAL_LOOKS", looks.to_str().unwrap())];
    let socket = world_child::socket_dir(&d.file_name().unwrap().to_string_lossy()).join("s");
    let mut process = serve_env(&w, &socket, None, &envs);
    process.line("listening ", 600);
    let mut hands = many_hands(&w, &socket);
    many_born(&w, &mut hands, &|i| {
        let [x, z] = spots[i / 2];
        let end = if i % 2 == 0 { front } else { back };
        Vec3::new((x - 4_000) * 1000, 0, z * 1000 + end)
    });
    std::thread::sleep(Duration::from_secs(5));
    many_mark("idle", 20);
    many_mark("lifting", 0);
    let bodies = many_bodies(&w);
    let body = |i: usize| bodies[i];
    let pin = pinned_activity(&w, "mars:carry_activity");
    for i in 0..n {
        let invited = vec![body(2 * i + 1).to_value()];
        hands[2 * i].send(
            "activity:offer",
            w.ground,
            BTreeMap::from([
                (1, pin.clone()),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(invited)),
            ]),
        );
    }
    let mut offered = Vec::new();
    for i in 0..n {
        let got = socket_end(&mut hands[2 * i].s);
        assert_eq!(got.kind, 1, "offer {i}: {got:?}");
        offered.push(got.entries);
    }
    let crews = many_made(&w, &offered);
    // Everybody asks, then everybody's answer is read: how many were taken, and the first that was not.
    let all = |hands: &mut Vec<Hand>, what: &str, side: usize, ask: &dyn Fn(&mut Hand, usize)| {
        for i in 0..n {
            ask(&mut hands[2 * i + side], i);
        }
        let got: Vec<Got> = (0..n).map(|i| socket_end(&mut hands[2 * i + side].s)).collect();
        let no: Vec<_> = got.iter().enumerate().filter(|(_, g)| g.kind != 1).collect();
        eprintln!("TRIAL asked {what}: {} of {n} taken; {:?}", n - no.len(), no.first());
        n - no.len()
    };
    all(&mut hands, "accept", 1, &|h, i| h.send("activity:accept", crews[i], BTreeMap::new()));
    let lifted = all(&mut hands, "lift", 0, &|h, i| {
        let load = nodes[&format!("crate{i}")].to_value();
        h.send("carry:lift", crews[i], BTreeMap::from([(1, load)]));
    });
    std::thread::sleep(Duration::from_secs(5));
    many_mark("held over open ground", 12);
    eprintln!("TRIAL mark looks over open ground");
    std::fs::write(&looks, "").unwrap();
    std::thread::sleep(Duration::from_secs(10));
    many_mark("walking", 0);
    let walked = all(&mut hands, "walk", 0, &|h, i| {
        let [x, z] = spots[i];
        h.walk_to(w.ground, Vec3::new(x * 1000, 0, z * 1000 + front));
    });
    std::thread::sleep(Duration::from_secs(5));
    many_mark("held where there is no room", 12);
    eprintln!("TRIAL mark restart");
    let sequences: Vec<u64> = hands.drain(..).map(|h| h.sequence).collect();
    drop(process);
    process = serve_env(&w, &socket, None, &envs);
    process.line("listening ", 600);
    let told = many_lines(&process, "worldd: carry.no-clear-ground", n, 120);
    eprintln!("TRIAL {n} loads: {lifted} lifted, {walked} walked, {told} find no place after the restart");
    let mut hands = many_hands(&w, &socket);
    for (h, sequence) in hands.iter_mut().zip(sequences) {
        h.sequence = sequence;
    }
    many_mark("kept with no place", 45);
    eprintln!("TRIAL mark looks with no place");
    std::fs::write(&looks, "").unwrap();
    std::thread::sleep(Duration::from_secs(10));
    many_mark("leaving", 0);
    all(&mut hands, "leave", 1, &|h, i| h.send("activity:leave", crews[i], BTreeMap::new()));
    many_mark("one left of each", 40);
    many_mark("leaving", 0);
    for i in 0..n {
        hands[2 * i].send("activity:leave", crews[i], BTreeMap::new());
    }
    std::thread::sleep(Duration::from_secs(10));
    many_mark("nobody left", 40);
    eprintln!("TRIAL mark end");
    let health = std::fs::read_to_string(w.dir.join("health.json")).unwrap();
    let at = health.find("loads_in_air").unwrap_or(0);
    eprintln!("TRIAL health {}", &health[at..(at + 120).min(health.len())]);
    drop(process);
    let _ = std::fs::remove_dir_all(&d);
}
