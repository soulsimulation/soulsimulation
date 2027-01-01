//! #3603: today's rowing punts on Eden. Every standing water of Eden's facts, its depth under its level at a few points
//! and the mooring the punt/1 search finds on it, printed. Needs the generated Eden 2026 facts file (`EDEN_FACTS`):
//! `cargo test -p worldd --test punts -- --ignored --nocapture` from `v2/`.

use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::rules::json::{self, Value as Json};
use sim::courses::punts::{Hull, floating, moorings_of};
use sim::ground::{Scene, Terrain};
use sim::walk::town::Town;
use worldd::{courses, hulls};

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

/// All of Eden from its facts file (`EDEN_FACTS`): every kind's entry, the facts with the boats' courses, its nodes by
/// name, and the ground as it is walked.
struct Eden {
    entries: Vec<(String, Json)>,
    facts: String,
    nodes: std::collections::BTreeMap<String, Id>,
    ground: Id,
    header: replica::effects::Header,
    town: Town,
    waters: worldd::courses::Waters,
}

impl Eden {
    fn read() -> Eden {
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
        let doors = sim::links::Doors::new(header.clone(), im.rules, im.tree.to_state().next);
        let town = sim::walk::town::Town::new(im.tree, ground, doors).expect("the town");
        let waters = sim::courses::punts::waters_of(&town.tree, ground).unwrap();
        Eden {
            entries,
            facts,
            nodes: im.nodes,
            ground,
            header,
            town,
            waters,
        }
    }
}

type Ring = [[i64; 2]; 4];

/// Whether a boat that goes from `here` and comes to `end`, short of `line`, which its middle alone comes to, had room to
/// go on: what is before its bow for the next 2 m, 4 m where it lies still (it goes nowhere that is under 2 m off, short of
/// what it keeps clear of), is all water, read point by point a quarter of a metre apart, and no box and none of the
/// `others` is in it. A reading of its own, not the world's: how far, µm.
fn room(
    (town, (waters, terrain)): (&Town, &worldd::courses::Waters),
    (boat, others): (Id, &[(Id, Ring)]),
    hull: Hull,
    (here, line, end): (Vec3, Vec3, Vec3),
) -> Option<i64> {
    let far = |a: Vec3, b: Vec3| ((a.x - b.x) as f64).hypot((a.z - b.z) as f64);
    let (went, could) = (far(here, end), far(here, line));
    // The line itself ends 3 m short of the land; half a metre is kept before a box.
    if could - went < 2.1e6 {
        return None;
    }
    let tops = town.open_ground().and_then(|(_, tops)| tops);
    let tops = tops.as_deref().or(terrain.as_ref());
    let (x, z) = (
        (line.x - here.x) as f64 / could,
        (line.z - here.z) as f64 / could,
    );
    let at = |ahead: f64, side: f64| {
        [
            here.x + (x * ahead - z * side) as i64,
            here.z + (z * ahead + x * side) as i64,
        ]
    };
    // Two convex outlines are apart when a side of one has all of the other beyond it.
    let apart = |a: &Ring, b: &Ring| {
        let beyond = |a: &Ring, b: &Ring| {
            (0..4).any(|k| {
                let (p, q) = (a[k], a[(k + 1) % 4]);
                let side = |o: [i64; 2]| {
                    i128::from(q[0] - p[0]) * i128::from(o[1] - p[1])
                        - i128::from(q[1] - p[1]) * i128::from(o[0] - p[0])
                };
                let own = side(a[(k + 2) % 4]).signum();
                b.iter().all(|&o| side(o).signum() == -own)
            })
        };
        beyond(a, b) || beyond(b, a)
    };
    let [half, front] = hull.half.map(|v| v as f64);
    let reach = (half + front) as i64 + 5_000_000;
    let bb = [end.x - reach, end.z - reach, end.x + reach, end.z + reach];
    let boxes: Vec<_> = (town.boxes_near(bb, boat))
        .filter(|(id, _)| !others.iter().any(|o| o.0 == *id))
        .filter(|(_, b)| b.y1 > here.y - 120_000 && b.y0 < here.y + 1_000_000)
        .map(|(_, b)| b.ring)
        .chain(others.iter().filter(|o| o.0 != boat).map(|o| o.1))
        .collect();
    // From its middle on where it lies still, as its own bank may hold its side; from its bow on, where it has gone.
    let (from, to) = match went < 2e6 {
        true => (0.0, front + 4e6),
        false => (went + front, went + front + 2e6),
    };
    let wide = half + 1e5;
    let way = [at(from, -wide), at(to, -wide), at(to, wide), at(from, wide)];
    let (ahead, across) = (((to - from) / 2.5e5) as i32, (half / 1.25e5) as i32 + 1);
    let free = boxes.iter().all(|b| apart(b, &way))
        && (0..=ahead).all(|i| {
            (0..=across).all(|k| {
                let side = wide * (2.0 * f64::from(k) / f64::from(across) - 1.0);
                let p = at(from + f64::from(i) * 2.5e5, side);
                floating(waters, tops, p[0], p[1])
            })
        });
    free.then_some((could - went) as i64)
}

/// #11169: how many of 72 directions each boat of Eden can set off in from where it lies, 40 m off: before, its middle
/// alone over the water, and now, all of it clear. None that could set off is shut in, and what shuts the others is said.
#[test]
#[ignore = "needs the generated Eden 2026 facts file"]
fn eden_boats_and_the_ways_they_have() {
    let Eden {
        entries,
        facts,
        nodes,
        ground,
        town,
        waters,
        ..
    } = Eden::read();
    let tree = &town.tree;
    let kinds = Json::Obj(entries.clone());
    let about = hulls::About {
        entries: &kinds,
        town: &town,
    };
    let name = |id| {
        let n = tree.node(tree.handle(id).unwrap()).unwrap();
        import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned()
    };
    // Every boat as it lies, and where one of them is held up with room before it.
    let others: Vec<(Id, Ring)> = (tree.children(tree.handle(ground).unwrap()).unwrap())
        .iter()
        .filter_map(|&h| {
            let n = tree.node(h).unwrap();
            let at = worldd::carrier::home_of(n.fields())?;
            let [x, z] = hulls::hull(tree, &kinds, n.id())?.half;
            let turn = n.place().unwrap().orientation;
            let corner = |x, z| at.plus(turn.rotate(Vec3::new(x, 0, z)).unwrap()).unwrap();
            let ring = [corner(-x, -z), corner(x, -z), corner(x, z), corner(-x, z)];
            Some((n.id(), ring.map(|p| [p.x, p.z])))
        })
        .collect();
    let mut held = Vec::new();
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
            let ahead = Vec3::new(40_000_000, 0, 0);
            let turn = Quat::from_yaw_mdeg(k * 5_000).unwrap();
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
            if let Some(line) = was {
                let hull = hulls::hull(tree, &kinds, n.id()).unwrap();
                let end = *got.as_ref().unwrap_or(&here);
                if let Some(free) =
                    room((&town, &waters), (n.id(), &others), hull, (here, line, end))
                {
                    let went = (end.x - here.x) as f64 / 1e6;
                    let why = got
                        .as_ref()
                        .err()
                        .and_then(|w| w.as_ref().map(|w| &w.detail));
                    println!(
                        "held {} {here:?} {}: {went} m in x, {free} more, {why:?}",
                        name(n.id()),
                        k * 5
                    );
                    held.push(n.id());
                }
            }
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
        let id = nodes[row.expect(name).get("id").and_then(Json::str).unwrap()];
        let n = tree.node(tree.handle(id).unwrap()).unwrap();
        (id, worldd::carrier::home_of(n.fields()).expect("afloat"))
    };
    let goes = |(id, here): (_, Vec3), to| {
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
        ("park-pond-rowing-boat", 5.0),
    ] {
        let (id, here) = boat(name);
        let m = |v: i64| v as f64 / 1e6;
        let far = |go: &dyn Fn([i64; 2]) -> Option<Vec3>| {
            let ends = (0..72).filter_map(|k| {
                let ahead = Vec3::new(400_000_000, 0, 0);
                let turn = Quat::from_yaw_mdeg(k * 5_000).unwrap();
                let p = here.plus(turn.rotate(ahead).unwrap()).unwrap();
                go([p.x, p.z])
            });
            let off = |p: &Vec3| m(p.x - here.x).hypot(m(p.z - here.z));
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
    // Three of the four in the canal lie at its banks since #11760, so that they are boarded at their side, and it is 6.6 m
    // wide: a straight way off a bank comes to the other one soon, and a second steer, from the middle, goes along it under
    // its two bridges. The least of each is a tenth or so under what was measured on 1 Jan 2027: 49.8 and 73.2, 14.9 and
    // 38.3, 14.9 and 73.1, 49.8 and 62.0 m. `lay` is where it lay across the canal before, m.
    for (name, lay, least) in [
        ("land-canal-canoe-north", 136.5, [44.0, 65.0]),
        ("land-canal-boat-south", 136.5, [13.0, 34.0]),
        ("canal-rowing-boat", 137.8, [13.0, 65.0]),
        ("canal-narrowboat-1", 135.2, [44.0, 55.0]),
    ] {
        let (id, here) = boat(name);
        let m = |v: i64| v as f64 / 1e6;
        let off = |p: Vec3| m(p.x - here.x).hypot(m(p.z - here.z));
        let all = |from: Vec3, far: i64| {
            (0..72).filter_map(move |k| {
                let turn = Quat::from_yaw_mdeg(k * 5_000).unwrap();
                let p = from
                    .plus(turn.rotate(Vec3::new(far, 0, 0)).unwrap())
                    .unwrap();
                goes((id, from), [p.x, p.z]).ok()
            })
        };
        let one = all(here, 400_000_000).map(off).fold(0.0, f64::max);
        let out = [4_000_000, 8_000_000, 12_000_000];
        let out: Vec<Vec3> = out.into_iter().flat_map(|far| all(here, far)).collect();
        let two = out.iter().flat_map(|&p| all(p, 400_000_000));
        let two = two.map(off).fold(0.0, f64::max);
        let lay = Vec3::new((lay * 1e6) as i64, here.y, here.z);
        let once = all(lay, 400_000_000).map(off).fold(0.0, f64::max);
        println!(
            "canal {name}: {one:.1} m off in one steer, {two:.1} m in two; {once:.1} m in one from where it lay before"
        );
        if one < least[0] || two < least[1] || held.contains(&id) {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// #11169: what one steer costs the world's clock, taken and refused, by the size of the hull: the dearest of 24 directions
/// from where each rowing boat of Eden lies, each the best of three. None may hold the world up for more than 10 ms.
#[test]
#[ignore = "a measure: needs the generated Eden 2026 facts file; release build"]
#[allow(clippy::disallowed_methods)] // It times an answer; no world reads it (K7).
fn eden_what_a_steer_costs_by_its_size() {
    let eden = Eden::read();
    let (tree, ground) = (&eden.town.tree, eden.ground);
    let sized = |wide: i64, long: i64| {
        let mut entries = eden.entries.clone();
        for (kind, entry) in &mut entries {
            let Json::Obj(parts) = entry else { continue };
            let Some((_, Json::Obj(shape))) = parts.iter_mut().find(|(k, _)| k == "geometry")
            else {
                continue;
            };
            for (k, v) in shape {
                if kind == "eden:rowing_boat" && k == "bounds_mm" {
                    let size = [wide, 1_000, long].map(|n| Json::Int(i128::from(n)));
                    *v = Json::Arr(size.to_vec());
                }
            }
        }
        Json::Obj(entries)
    };
    let boats: Vec<(Id, Vec3)> = (tree.children(tree.handle(ground).unwrap()).unwrap().iter())
        .filter_map(|&h| {
            let n = tree.node(h).unwrap();
            let name = import_eden::entry_name(n.kind().as_str(), n.fields());
            let home = worldd::carrier::home_of(n.fields())?;
            (name == "eden:rowing_boat").then_some((n.id(), home))
        })
        .collect();
    assert!(!boats.is_empty());
    let mut dear = Vec::new();
    for long in [4_000, 12_000, 30_000, 80_000, 100_000, 300_000] {
        for wide in [long / 4, long] {
            let kinds = sized(wide, long);
            let about = hulls::About {
                entries: &kinds,
                town: &eden.town,
            };
            // Taken, then refused: how many, and the longest.
            let mut seen = [(0, 0u128); 2];
            for &(id, here) in &boats {
                let hull = hulls::hull(tree, &kinds, id).unwrap();
                assert_eq!(
                    hull.half,
                    [wide * 500, long * 500],
                    "its size is what is measured"
                );
                for k in 0..24 {
                    let turn = Quat::from_yaw_mdeg(k * 15_000).unwrap();
                    let p = here
                        .plus(turn.rotate(Vec3::new(1_000_000_000, 0, 0)).unwrap())
                        .unwrap();
                    let mut best = u128::MAX;
                    let mut taken = false;
                    for _ in 0..3 {
                        let (on, way) = ((id, ground), (here, [p.x, p.z]));
                        let t = std::time::Instant::now();
                        let got = hulls::way(tree, about, id, on, &eden.waters, way, 0);
                        best = best.min(t.elapsed().as_micros());
                        taken = got.is_ok();
                    }
                    let row = &mut seen[usize::from(!taken)];
                    *row = (row.0 + 1, row.1.max(best));
                }
            }
            println!(
                "steer {} m by {} m: {} taken, {} us at most; {} refused, {} us at most",
                long / 1_000,
                wide / 1_000,
                seen[0].0,
                seen[0].1,
                seen[1].0,
                seen[1].1
            );
            if seen.iter().any(|s| s.1 > 10_000) {
                dear.push((long, wide));
            }
        }
    }
    let t = std::time::Instant::now();
    sim::courses::punts::waters_of(tree, ground).unwrap();
    println!(
        "the waters, read at every steer: {} us",
        t.elapsed().as_micros()
    );
    assert!(dear.is_empty(), "over 10 ms: {dear:?}");
}

/// #11169: what 50 boats more, all under way at once, cost each tick of Eden, and a steer among them: no hull is looked at
/// on the way, so a tick's part is far under the steer's. The dearest of 200 ticks, over their whole way and after it.
#[test]
#[ignore = "a measure: needs the generated Eden 2026 facts file; release build"]
#[allow(clippy::disallowed_methods)] // It times an answer; no world reads it (K7).
fn eden_what_fifty_boats_under_way_cost_a_tick() {
    use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope};
    use replica::effects::{Part, Rest};
    use replica::encode::{Value, encode};
    use replica::ids::Scope;
    use replica::pose::{Frame, Pose};
    use replica::schedule::{F_COURSE, F_STEER, course::Course};
    use replica::world_model::Audience;
    use sim::courses::punts::{Steer, once_through};
    use std::collections::BTreeMap;
    let eden = Eden::read();
    let mut tree = eden.town.tree.frozen();
    let kinds = Json::Obj(eden.entries.clone());
    let about = hulls::About {
        entries: &kinds,
        town: &eden.town,
    };
    let ground = eden.ground;
    let way = |tree: &replica::tree::Tree, id: Id, here: Vec3, k: i64| {
        let turn = Quat::from_yaw_mdeg(k * 15_000).unwrap();
        let p = here
            .plus(turn.rotate(Vec3::new(40_000_000, 0, 0)).unwrap())
            .unwrap();
        hulls::way(
            tree,
            about,
            id,
            (id, ground),
            &eden.waters,
            (here, [p.x, p.z]),
            0,
        )
    };
    // A rowing boat of Eden, and a way it takes.
    let (like, here, end) = (tree.children(tree.handle(ground).unwrap()).unwrap().iter())
        .filter_map(|&h| {
            let n = tree.node(h).unwrap();
            let name = import_eden::entry_name(n.kind().as_str(), n.fields());
            let here = worldd::carrier::home_of(n.fields())?;
            (name == "eden:rowing_boat").then_some((n.id(), here))
        })
        .find_map(|(id, here)| {
            let end = (0..24).find_map(|k| way(&tree, id, here, k).ok())?;
            Some((id, here, end))
        })
        .expect("one sets off");
    let (kind, place, mut fields) = {
        let n = tree.node(tree.handle(like).unwrap()).unwrap();
        (n.kind().clone(), n.place().unwrap(), n.fields().clone())
    };
    let own = Course::read(&fields[&F_COURSE]).unwrap();
    let going = once_through(here, &[(end, 0)], 0, own.speed).unwrap();
    let steer = Steer {
        by: like,
        own,
        left: 0,
        wake: vec![here],
    };
    fields.insert(F_COURSE, going.to_value());
    fields.insert(F_STEER, steer.to_value());
    let audience = Audience::Everyone;
    let put = (1..=50).map(|n| ChangeRec {
        change: Change::Create {
            node: Id::new(Scope([0x5e; 16]), n).unwrap(),
            kind: kind.clone(),
            pose: Pose {
                frame: Frame {
                    node: ground,
                    slot: None,
                },
                position: place.position,
                orientation: place.orientation,
                support: place.support,
            },
            audience,
            fields: fields.clone(),
        },
        rest: Rest::new(),
    });
    let made = Effect {
        envelope: Envelope {
            sequence: tree.next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node: ground,
        },
        body: Body::Changes(put.collect()),
        events: None,
        rest: Rest::new(),
    };
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes(eden.header.hash().to_bytes())),
        (2, Value::Array(vec![made.to_value()])),
    ]));
    let part = Part::read(&encode(&part).unwrap()).unwrap();
    tree.apply(&eden.header, &part).unwrap();

    let mut slots = sim::slots::Slots::new();
    let mut steered = worldd::carrier::restore(&tree, &mut slots).unwrap();
    assert_eq!(steered.len(), 50, "all of them under way");
    let (mut dearest, mut home) = (0, 0);
    for n in 0..200 {
        let now = n * 1_000_000;
        let t = std::time::Instant::now();
        home += worldd::carrier::settle(&tree, &mut slots, &mut steered, now).len();
        dearest = dearest.max(t.elapsed().as_micros());
    }
    let mut steered_at = 0;
    for k in 0..24 {
        let mut best = u128::MAX;
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let _ = way(&tree, like, here, k);
            best = best.min(t.elapsed().as_micros());
        }
        steered_at = steered_at.max(best);
    }
    println!(
        "steer: 50 boats under way: {dearest} us a tick at most ({home} sent home); one steer among them {steered_at} us"
    );
    assert!(
        dearest <= 1_000 && steered_at <= 10_000,
        "{dearest} {steered_at}"
    );
}

/// #11169: what one look costs, by the shore it is taken against: a hull of 100 m by 25 m on a plain sea, in a lake with
/// 4,000 points to its shore and on a river of 400 pieces. That each is bounded by the count, not by the shore, is asked.
#[test]
#[ignore = "a measure: release build"]
#[allow(clippy::disallowed_methods)] // It times an answer; no world reads it (K7).
fn what_a_look_costs_by_its_shore() {
    use sim::courses::punts::{LOOKS, reach_whole};
    use sim::ground::scene::Water;
    let m = 1_000_000;
    let place = Id::new(replica::ids::Scope([0x36; 16]), 1).unwrap();
    let round = |n: i64, far: i64| -> Vec<[i64; 2]> {
        (0..n)
            .map(|k| {
                let turn = Quat::from_yaw_mdeg(k * 360_000 / n).unwrap();
                let far = (far - k % 2 * 3) * m;
                let p = turn.rotate(Vec3::new(far, 0, 0)).unwrap();
                [p.x, p.z]
            })
            .collect()
    };
    let water = |ring: Vec<[i64; 2]>, line: Vec<[i64; 2]>| Water {
        place,
        ring,
        line,
        width: 400 * m,
        level: m,
    };
    let river = (0..=400).map(|k| [(k - 200) * 4 * m, k % 2 * m]).collect();
    let mut dear = Vec::new();
    for (name, water) in [
        ("a sea of 8 points", water(round(8, 900), Vec::new())),
        (
            "a lake of 4000 points",
            water(round(4_000, 900), Vec::new()),
        ),
        (
            "a small lake of 4000 points",
            water(round(4_000, 120), Vec::new()),
        ),
        ("a river of 400 pieces", water(Vec::new(), river)),
    ] {
        for [wide, long] in [[2, 4], [25, 100], [100, 100], [200, 200]] {
            let hull = Hull {
                half: [wide * m / 2, long * m / 2],
            };
            let (mut best, mut took, mut off) = (u128::MAX, 0, 0);
            for _ in 0..5 {
                let looks = std::cell::Cell::new(LOOKS);
                let t = std::time::Instant::now();
                let on = (std::slice::from_ref(&water), None, None);
                let end = reach_whole(on, Vec3::new(0, m, 0), [1_100 * m, 0], hull, &[], &looks);
                best = best.min(t.elapsed().as_micros());
                took = LOOKS - looks.get();
                off = end.map_or(0, |p| p.x / m);
            }
            println!(
                "look {name}, {long} m by {wide} m: {off} m, {took} looks, {best} us, {} ns a look",
                best * 1_000 / u128::from(took.max(1).unsigned_abs())
            );
            if best > 10_000 {
                dear.push((name, long, wide));
            }
        }
    }
    assert!(dear.is_empty(), "over 10 ms: {dear:?}");
}
