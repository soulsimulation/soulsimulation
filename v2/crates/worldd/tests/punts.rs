//! #3603: today's rowing punts on Eden. Every standing water of Eden's facts, its depth under its level at a few points
//! and the mooring the punt/1 search finds on it, printed. Needs the generated Eden 2026 facts file (`EDEN_FACTS`):
//! `cargo test -p worldd --test punts -- --ignored --nocapture` from `v2/`.

use sim::courses::punts::moorings_of;
use sim::ground::{Scene, Terrain};

#[test]
#[ignore = "needs the generated Eden 2026 facts file"]
fn eden_waters_and_their_punts() {
    let facts = std::env::var("EDEN_FACTS").expect("EDEN_FACTS");
    let im = import_eden::load(&std::fs::read_to_string(facts).unwrap()).expect("Eden loads");
    let ground = im.nodes["ground"];
    let tree = &im.tree;
    let terrain = Terrain::of(tree, ground).unwrap();
    let gh = tree.handle(ground).unwrap();
    for &c in tree.children(gh).unwrap() {
        let n = tree.node(c).unwrap();
        if !matches!(n.fields().get(&sim::ground::scene::F_PLACE_OF), Some(replica::encode::Value::Text(t)) if t.as_str() == "eden:water")
        {
            continue;
        }
        let s = Scene::of_child(tree, gh, c, terrain.as_ref()).unwrap();
        for w in &s.waters {
            let (mut x, mut z) = (0i128, 0i128);
            for p in &w.ring {
                x += i128::from(p[0]);
                z += i128::from(p[1]);
            }
            let k = w.ring.len().max(1) as i128;
            let c = [(x / k) as i64, (z / k) as i64];
            let bed = terrain.as_ref().and_then(|t| t.height_at(c[0], c[1]));
            println!(
                "water {}: {} points, level {} mm, bed at its centroid ({:.1}, {:.1}) m: {:?} mm",
                replica::world_model::show(w.place),
                w.ring.len(),
                w.level / 1000,
                c[0] as f64 / 1e6,
                c[1] as f64 / 1e6,
                bed.map(|b| b / 1000)
            );
        }
    }
    let found = moorings_of(tree, ground).unwrap();
    for m in &found {
        println!(
            "punt on {}: home ({:.1}, {:.1}) m, plank ({:.1}, {:.1}) m",
            replica::world_model::show(m.water),
            m.home.x as f64 / 1e6,
            m.home.z as f64 / 1e6,
            m.door.x as f64 / 1e6,
            m.door.z as f64 / 1e6
        );
    }
    assert!(!found.is_empty(), "Eden has a punt, as today");
}

/// #11169: how many of 72 directions each boat of Eden can set off in from where it lies, 40 m off: before, its middle
/// alone over the water, and now, all of it clear. None that could set off is shut in, and what shuts the others is said.
#[test]
#[ignore = "needs the generated Eden 2026 facts file"]
fn eden_boats_and_the_ways_they_have() {
    use replica::rules::json::{self, Value as Json};
    use worldd::{courses, hulls};
    let mut entries = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/kinds"
    ))];
    while let Some(dir) = dirs.pop() {
        for f in std::fs::read_dir(dir).unwrap() {
            let f = f.unwrap().path();
            if f.is_dir() {
                dirs.push(f);
            } else if f.extension().is_some_and(|e| e == "json") {
                let entry = json::parse(&std::fs::read_to_string(&f).unwrap()).unwrap();
                if let Some(kind) = entry.get("kind").and_then(Json::str) {
                    entries.push((kind.to_owned(), entry));
                }
            }
        }
    }
    let facts = std::env::var("EDEN_FACTS").expect("EDEN_FACTS");
    let facts = std::fs::read_to_string(facts).unwrap();
    let facts = courses::facts(&facts, &entries, |_| ()).unwrap();
    let im = import_eden::load(&facts).expect("Eden loads");
    let ground = im.nodes["ground"];
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let doors = sim::links::Doors::new(header, im.rules, im.tree.to_state().next);
    let town = sim::walk::town::Town::new(im.tree, ground, doors).expect("the town");
    let tree = &town.tree;
    let waters = sim::courses::punts::waters_of(tree, ground).unwrap();
    let kinds = Json::Obj(entries.clone());
    let about = hulls::About {
        entries: &kinds,
        town: &town,
    };
    let name = |id| {
        let n = tree.node(tree.handle(id).unwrap()).unwrap();
        import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned()
    };
    let (mut boats, mut shut_in) = (0, Vec::new());
    for &h in tree.children(tree.handle(ground).unwrap()).unwrap() {
        let n = tree.node(h).unwrap();
        let entry = entries.iter().find(|(k, _)| *k == name(n.id()));
        if entry.is_none_or(|(_, e)| courses::boat_speed(e).is_none()) {
            continue;
        }
        let Some(here) = worldd::carrier::home_of(n.fields()) else {
            continue;
        };
        boats += 1;
        let (mut before, mut now, mut told) = (0, 0, 0);
        let mut by = std::collections::BTreeMap::new();
        for k in 0..72 {
            let ahead = replica::pose::Vec3::new(40_000_000, 0, 0);
            let turn = replica::pose::Quat::from_yaw_mdeg(k * 5_000).unwrap();
            let p = here.plus(turn.rotate(ahead).unwrap()).unwrap();
            let to = [p.x, p.z];
            let was = sim::courses::punts::reach(&waters.0, waters.1.as_ref(), here, to);
            before += u32::from(was.is_some());
            let got = hulls::way(
                tree,
                about,
                n.id(),
                (n.id(), ground),
                &waters,
                (here, to),
                0,
            );
            let Err(Some(why)) = got else {
                now += u32::from(got.is_ok());
                continue;
            };
            told += u32::from(why.detail.contains("next: steer it to ("));
            if was.is_some() {
                let what = why.detail.split_once(" m: ").unwrap().1;
                let what = what.split_once(" is in its way").unwrap().0;
                let node = (tree.children(tree.handle(ground).unwrap()).unwrap().iter())
                    .map(|&c| tree.node(c).unwrap().id())
                    .find(|id| replica::world_model::show(*id) == what);
                *by.entry(node.map_or(what.to_owned(), name)).or_insert(0) += 1;
            }
        }
        println!(
            "{} {} at ({:.1}, {:.1}) m: {before} before, {now} now, {told} told another way; shut by {by:?}",
            name(n.id()),
            replica::world_model::show(n.id()),
            here.x as f64 / 1e6,
            here.z as f64 / 1e6
        );
        if before > 0 && now == 0 {
            shut_in.push(n.id());
        }
    }
    assert!(boats > 20, "Eden's boats: {boats}");
    assert!(shut_in.is_empty(), "shut in: {shut_in:?}");

    // The trips Souls are known to make come where they came before, back too: a boat lands along the way it went. The
    // others reach open water, this far out in the best of the 72 directions.
    let rows = json::parse(&facts).unwrap();
    let boat = |name: &str| {
        let rows = rows.get("things").and_then(Json::arr).unwrap();
        let row = (rows.iter()).find(|r| r.get("name").and_then(Json::str) == Some(name));
        let id = im.nodes[row.expect(name).get("id").and_then(Json::str).unwrap()];
        let n = tree.node(tree.handle(id).unwrap()).unwrap();
        (id, worldd::carrier::home_of(n.fields()).expect("afloat"))
    };
    let goes = |(id, here): (_, replica::pose::Vec3), to| {
        hulls::way(tree, about, id, (id, ground), &waters, (here, to), 0)
    };
    let mut failed = Vec::new();
    for (name, to, comes) in [
        (
            "harbour-rowing-boat-1",
            [16_000_000, 182_000_000],
            [16_000_000, 182_000_000],
        ),
        // Before, it went on through the boat moored ahead of it (marina-sailboat-8, at z 163 m).
        (
            "marina-sailboat-6",
            [126_600_000, 175_000_000],
            [126_600_000, 162_380_000],
        ),
    ] {
        let (id, here) = boat(name);
        let was = sim::courses::punts::reach(&waters.0, waters.1.as_ref(), here, to);
        let end = goes((id, here), to);
        println!("trip {name} from {here:?} to {to:?}: before {was:?}, now {end:?}");
        if !end.is_ok_and(|end| [end.x, end.z] == comes) {
            failed.push(name);
        }
    }
    // The others as far as the best of the directions takes them, 400 m at most: before and now.
    for (name, least) in [
        ("land-west-lake-rowboat", 60.0),
        ("harbour-motorboat", 60.0),
        ("harbour-rowing-boat-1", 60.0),
        ("harbour-rowing-boat-2", 60.0),
        ("marina-sailboat-6", 60.0),
        ("land-harbour-sailboat", 60.0),
        // Under the canal's two bridges, as before, but no longer through the boats that are moored in it.
        ("land-canal-canoe-north", 45.0),
        ("land-canal-boat-south", 25.0),
        ("canal-rowing-boat", 20.0),
        ("canal-narrowboat-1", 50.0),
        ("park-pond-rowing-boat", 5.0),
    ] {
        let (id, here) = boat(name);
        let m = |v: i64| v as f64 / 1e6;
        let far = |go: &dyn Fn([i64; 2]) -> Option<replica::pose::Vec3>| {
            let ends = (0..72).filter_map(|k| {
                let ahead = replica::pose::Vec3::new(400_000_000, 0, 0);
                let turn = replica::pose::Quat::from_yaw_mdeg(k * 5_000).unwrap();
                let p = here.plus(turn.rotate(ahead).unwrap()).unwrap();
                go([p.x, p.z])
            });
            let off = |p: &replica::pose::Vec3| m(p.x - here.x).hypot(m(p.z - here.z));
            ends.max_by(|a, b| off(a).total_cmp(&off(b)))
                .map(|p| (off(&p), p))
        };
        let was = far(&|to| sim::courses::punts::reach(&waters.0, waters.1.as_ref(), here, to));
        let now = far(&|to| goes((id, here), to).ok());
        let (was, now) = (was.expect(name), now.unwrap_or((0.0, here)));
        let there = match goes((id, here), [was.1.x, was.1.z]) {
            Ok(end) => format!("comes to ({:.1}, {:.1})", m(end.x), m(end.z)),
            Err(why) => why.map_or("no water".to_owned(), |w| w.detail),
        };
        println!(
            "trip {name} from ({:.2}, {:.2}) m: before {:.1} m, to ({:.1}, {:.1}), now it {there}; its longest now {:.1} m, to \
             ({:.1}, {:.1})",
            m(here.x),
            m(here.z),
            was.0,
            m(was.1.x),
            m(was.1.z),
            now.0,
            m(now.1.x),
            m(now.1.z)
        );
        if now.0 <= least {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
