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
            // As far as it comes that way, before what it has no room to go by.
            if why.detail.contains("as far as it comes") {
                now += 1;
                continue;
            }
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
        let way = hulls::way(tree, about, id, (id, ground), &waters, (here, to), 0);
        way.map(|points| *points.last().expect("an end"))
    };
    let mut failed = Vec::new();
    for (name, to, comes) in [
        (
            "harbour-rowing-boat-1",
            [16_000_000, 182_000_000],
            [16_000_000, 182_000_000],
        ),
        // Before, it went on through the boat moored ahead of it (marina-sailboat-8, at z 163 m); now round it.
        (
            "marina-sailboat-6",
            [126_600_000, 175_000_000],
            [126_600_000, 175_000_000],
        ),
        // The whole canal, off the bank it lies at and by the boats that are moored in it.
        (
            "canal-rowing-boat",
            [137_300_000, -31_000_000],
            [137_300_000, -31_000_000],
        ),
        (
            "land-canal-boat-south",
            [137_300_000, -31_000_000],
            [137_300_000, -31_000_000],
        ),
        (
            "land-canal-canoe-north",
            [137_300_000, -31_000_000],
            [137_300_000, -31_000_000],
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
        // Under the canal's two bridges, as before, and round the boats that are moored in it.
        ("land-canal-canoe-north", 60.0),
        ("land-canal-boat-south", 40.0),
        ("canal-rowing-boat", 60.0),
        // It is 2.1 m wide and the canal floats it over 4.8 m: a boat that lies in the middle leaves it no room.
        ("canal-narrowboat-1", 15.0),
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

/// #11552: Eden's rounds, a lap of the longest and a minute: who turns off its round or waits, how many entries an hour that
/// is, and what a look at everything afloat takes. As they are; then with a boat 40 m long across each round, that nobody
/// gets round: every look looks for a way in vain. Then two boats that meet in the canal, each on its way home: both come home.
/// Then one that comes home among several: by a boat that is moored in the middle of the canal, and by a long one that waits
/// behind it for good, for it has no room by that boat.
#[test]
#[ignore = "needs the generated Eden 2026 facts file"]
// What a look takes is measured on the real clock; nothing in the world reads it.
#[allow(clippy::disallowed_methods)]
fn eden_rounds_and_what_a_look_takes() {
    use replica::effects::{
        Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest,
    };
    use replica::rules::json::{self, Value as Json};
    use replica::schedule::course::{Course, Shape};
    use replica::schedule::{F_COURSE, F_STEER};
    use sim::courses::punts;
    use worldd::hulls::{About, gives_way};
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
    let facts = worldd::courses::facts(&facts, &entries, |_| ()).unwrap();
    let cases = [
        "as they are",
        "each round shut",
        "two home in the canal",
        "one home among several",
        "two too wide to pass in the canal",
    ];
    for (n, what) in cases.into_iter().enumerate() {
        let (shut, canal, among, wide) = (n == 1, n >= 2, n == 3, n == 4);
        let im = import_eden::load(&facts).expect("Eden loads");
        let log = Header::read(&im.log.0).unwrap();
        let ground = im.nodes["ground"];
        let mut live = im.tree;
        let town = import_eden::load(&facts).expect("Eden loads");
        let header = import_eden::header(town.nodes["world"], &town.rules).unwrap();
        let doors = sim::links::Doors::new(header, town.rules, town.tree.to_state().next);
        let town = sim::walk::town::Town::new(town.tree, ground, doors).expect("the town");
        let mut kinds = entries.clone();
        let on = |t: &replica::tree::Tree, id| {
            let n = t.node(t.handle(id).unwrap()).unwrap();
            n.fields().get(&F_COURSE).and_then(Course::read)
        };
        let all: Vec<_> = (live.children(live.handle(ground).unwrap()).unwrap().iter())
            .filter_map(|&h| {
                let n = live.node(h).unwrap();
                let course = n.fields().get(&F_COURSE).and_then(Course::read)?;
                let named = import_eden::entry_name(n.kind().as_str(), n.fields());
                Some((n.id(), named.to_owned(), course))
            })
            .collect();
        let rounds: Vec<_> = (all.iter())
            .filter(|(_, _, c)| c.shape == Shape::Loop && c.stations.len() > 2)
            .collect();
        let write = |live: &mut replica::tree::Tree, mut effects: Vec<Effect>| {
            for (n, e) in effects.iter_mut().enumerate() {
                e.envelope.sequence = live.next() + n as u64;
            }
            let part = Part::of_effects(log.hash().to_bytes(), effects).unwrap();
            live.apply(&log, &part).unwrap();
        };
        let set = |live: &replica::tree::Tree, node, fields: Vec<(u64, replica::encode::Value)>| {
            let changes = fields.into_iter().map(|(field, to)| ChangeRec {
                change: Change::Set {
                    node,
                    field,
                    to,
                    by: None,
                },
                rest: Rest::new(),
            });
            Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: live.node(live.handle(node).unwrap()).unwrap().audience(),
                    node,
                },
                body: Body::Changes(changes.collect()),
                events: None,
                rest: Rest::new(),
            }
        };
        let mut homeward = Vec::new();
        if canal {
            let rows = json::parse(&facts).unwrap();
            let rows = rows.get("things").and_then(Json::arr).unwrap();
            let other = match among {
                true => ("canal-narrowboat-1", 32_000_000),
                false => ("land-canal-boat-south", 36_000_000),
            };
            for (name, z) in [("land-canal-canoe-north", -7_000_000), other] {
                let row = (rows.iter()).find(|r| r.get("name").and_then(Json::str) == Some(name));
                let id = im.nodes[row.expect(name).get("id").and_then(Json::str).unwrap()];
                let (_, _, own) = all.iter().find(|(boat, ..)| *boat == id).expect(name);
                let home = own.stations[0].at;
                let from = replica::pose::Vec3::new(home.x, home.y, z);
                let way = punts::once_through(from, &[(home, 0)], 0, punts::ROWING).unwrap();
                let steer = punts::Steer {
                    by: im.nodes["world"],
                    own: own.clone(),
                    left: 0,
                    wake: vec![home],
                };
                let fields = vec![(F_COURSE, way.to_value()), (F_STEER, steer.to_value())];
                let put = set(&live, id, fields);
                write(&mut live, vec![put]);
                homeward.push((id, name, own.clone()));
            }
        }
        let mut as_large = |name: &str, half: [i64; 2]| {
            let kind = kinds.iter_mut().find(|(k, _)| k == name).unwrap();
            let text = kind.1.to_json();
            let hull = format!("\"solids_mm\":[[0,0,{},{},0,0,500]]", half[0], half[1]);
            // One that says no hull of its own is given one.
            let (from, to, hull) = match text.find("\"solids_mm\":") {
                Some(from) => (from, from + text[from..].find("]]").unwrap() + 2, hull),
                None => {
                    let from = text.find("\"geometry\":{").expect("its size") + 12;
                    (from, from, format!("{hull},"))
                }
            };
            kind.1 = json::parse(&format!("{}{hull}{}", &text[..from], &text[to..])).unwrap();
        };
        if wide {
            as_large("eden:rowing_boat", [1_300, 1_600]);
            as_large("eden:canoe", [1_300, 2_000]);
        }
        if shut {
            let long = "eden:rowing_boat";
            as_large(long, [700, 20_000]);
            let boats = all.iter().filter(|(_, k, _)| k == long);
            for ((_, _, round), (boat, _, berth)) in rounds.iter().zip(boats) {
                let (a, b) = (
                    round.stations[1].at,
                    round.stations[2 % round.stations.len()].at,
                );
                let mid = replica::pose::Vec3::new((a.x + b.x) / 2, a.y, (a.z + b.z) / 2);
                let mut lies = berth.clone();
                lies.stations.iter_mut().for_each(|s| s.at = mid);
                let put = set(&live, *boat, vec![(F_COURSE, lies.to_value())]);
                write(&mut live, vec![put]);
            }
        }
        let kinds = Json::Obj(kinds);
        let about = About {
            entries: &kinds,
            town: &town,
        };
        let mut slots = sim::slots::Slots::new();
        let mut steered = worldd::carrier::restore(&live, &mut slots).unwrap();
        let mut known = gives_way::Afloat::default();
        let lap = rounds
            .iter()
            .map(|(_, _, c)| c.load().unwrap().period)
            .max();
        let ends = lap.expect("a round") + 60_000_000;
        let (mut took, mut wrote) = (Vec::new(), std::collections::BTreeMap::new());
        let mut stuck = std::collections::BTreeSet::new();
        for now in (0..ends).step_by(1_000_000) {
            let home = worldd::carrier::settle(&live, &mut slots, &mut steered, now);
            write(&mut live, home);
            let clock = std::time::Instant::now();
            let kept = (&mut known, &mut steered);
            let effects = gives_way::look(&live, about, &mut slots, kept, now);
            took.push(clock.elapsed().as_micros());
            for e in &effects {
                *wrote.entry(e.envelope.node).or_insert(0) += 1;
                // Told that neither of two can let the other by.
                let mut words = e.events.iter().flatten();
                if words.any(|w| w.name.as_str() == gives_way::WAITING && w.fields.contains_key(&7))
                {
                    stuck.insert(e.envelope.node);
                }
            }
            write(&mut live, effects);
        }
        took.sort_unstable();
        println!(
            "{} things on a course, {} of them on a round, {} s, {}: a look takes {} us in the middle, {} us at 99 of 100, {} us at \
             the worst",
            all.len(),
            rounds.len(),
            ends / 1_000_000,
            what,
            took[took.len() / 2],
            took[took.len() * 99 / 100],
            took[took.len() - 1]
        );
        for (id, named, own) in &rounds {
            let n: i64 = wrote.get(id).copied().unwrap_or(0);
            let as_it_was = on(&live, *id).is_some_and(|c| c.stations == own.stations);
            println!(
                "{named} {}: a lap of {} s, {n} entries, {} an hour; on its round at the end: {as_it_was}",
                replica::world_model::show(*id),
                own.load().unwrap().period / 1_000_000,
                n * 3_600_000_000 / ends
            );
            // One comes to a boat that is moored in its round (the west lake's): it goes round it once a lap.
            assert!(shut || wide || (n <= 1 && as_it_was), "it keeps its round");
        }
        for (id, name, own) in &homeward {
            let at = on(&live, *id).unwrap();
            let home = at.stations == own.stations;
            let told = stuck.contains(id);
            let n = wrote.get(id);
            println!("{name}: {n:?} entries; home: {home}; told that neither can: {told}");
            assert!(home || wide && told, "{name} at its berth again: {at:?}");
        }
    }
}
