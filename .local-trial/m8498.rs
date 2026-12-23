#![allow(dead_code)]
mod common;
use import_eden::{F_DEF, F_SOLIDS, FLOOR, Import};
use replica::effects::{Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::world_model::{Audience, plain};
use sim::ground::OpenGround;
use sim::ground::scene::{Scene, solids_under};
use sim::links::{Building, Doors, Kind, swept};
use sim::ground::scene::Solid;
use replica::pose::Vec3;
use import_eden::F_LEVEL;
use sim::routes::{ALL, Map};
use sim::walk::town::{Fresh, Town};
use sim::walk::water::WALKER;
use std::collections::BTreeMap;
use std::time::Instant;

fn exported(file: &str) -> Import {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/import-eden").join(file);
    import_eden::load(&std::fs::read_to_string(path).expect("export the world's facts first")).expect("loads")
}
const WORLDS: [(&str, &str); 2] = [("Eden", "eden-2026.facts.json"), ("Mars", "mars-two.facts.json")];

fn read(im: &Import, size: Size, room: bool) -> (Map, Vec<Building>, u128) {
    let ground = im.nodes["ground"];
    let scene = Scene::of(&im.tree, ground).expect("the open ground");
    let tops = (scene.terrain.as_ref()).map(|t| t.with_tops(&[&scene.covers[..], &scene.tops[..]].concat()));
    let mut open = OpenGround::prepare(&scene, size.radius_mm()).expect("prepared");
    if let Some(t) = scene.terrain {
        open = open.on(t);
    }
    let cuts = open.cut_all(4);
    let mut best = u128::MAX;
    let mut out = None;
    for _ in 0..3 {
        let t0 = Instant::now();
        let (map, mut bs, joins) =
            Map::build_cut(&im.tree, ground, size, &|_| 0, &open, tops.as_ref(), &cuts, 1, room).expect("the map");
        for (i, l) in joins {
            bs[i].join(l);
        }
        best = best.min(t0.elapsed().as_micros());
        out = Some((map, bs));
    }
    let (m, b) = out.unwrap();
    (m, b, best)
}
fn def(im: &Import, id: Id) -> String {
    match im.tree.handle(id).and_then(|h| im.tree.node(h)).and_then(|n| n.fields().get(&F_DEF)) {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "?".into(),
    }
}
#[test]
#[ignore]
fn crossings_with_no_room() {
    for (world, file) in WORLDS {
        let im = exported(file);
        for size in Size::ALL {
            let (ends, a, t_ends) = read(&im, size, false);
            let (room, b, t_room) = read(&im, size, true);
            let apart = |has| ends.parts(has).iter().zip(&room.parts(has)).filter(|(a, b)| a != b).count();
            let (mut no, mut kept) = (0, 0);
            for (x, y) in a.iter().zip(&b) {
                for l in &x.links {
                    let m = y.link(l.id).expect("the same links");
                    if l.blocked == m.blocked && m.kept.is_none() {
                        continue;
                    }
                    let how = match m.blocked { Some(w) => { no += 1; w.to_owned() } None => { kept += 1; format!("kept {}", m.kept.unwrap() / 1000) } };
                    let p = x.place.position_of(l.line.first().copied().unwrap());
                    println!("ROOM {world} {size:?} {:?} of {} at {p}: {how}", l.kind, def(&im, x.thing));
                }
            }
            println!(
                "COUNT {world} {size:?}: {no} refused, {kept} kept; pieces cut off {} for one that swims, {} for a walker, of {}; map and buildings {} us by ends, {} us with room",
                apart(ALL), apart(WALKER), ends.parts(ALL).len(), t_ends, t_room
            );
        }
    }
}

/// Of those, the ones whose own thing's boxes are in nobody's way: refused or kept for what stands about them.
#[test]
#[ignore]
fn newly() {
    println!("\nBYTES Basis {} Building {} Link {}", size_of::<sim::walk::town::Basis>(), size_of::<Building>(), size_of::<sim::links::Link>());
    for (world, file) in WORLDS {
        let im = exported(file);
        let gh = im.tree.handle(im.nodes["ground"]).unwrap();
        for size in Size::ALL {
            let (_, a, _) = read(&im, size, false);
            let (_, b, _) = read(&im, size, true);
            let reach = (size.radius_mm() + 60) * 1000;
            let (mut own, mut new) = ([0, 0], [0, 0]);
            for (x, y) in a.iter().zip(&b) {
                let sol = im.tree.handle(x.thing).filter(|h| *h != gh).map(|h| solids_under(&im.tree, h, gh).unwrap()).unwrap_or_default();
                for l in &x.links {
                    let m = y.link(l.id).unwrap();
                    if l.blocked == m.blocked && m.kept.is_none() { continue; }
                    let line: Vec<Vec3> = l.line.iter().map(|p| x.place.point(*p).unwrap()).collect();
                    let k = usize::from(m.kept.is_some());
                    if swept::worst(&line, &sol, reach).is_some() { own[k] += 1; } else {
                        new[k] += 1;
                        println!("NEW {world} {size:?} {:?} of {} at {}: {:?} kept {:?}", l.kind, def(&im, x.thing), x.place.position_of(l.line[0]), m.blocked, m.kept.map(|k| k / 1000));
                    }
                }
            }
            println!("NEW-COUNT {world} {size:?}: by its own thing's boxes {} refused, {} kept; only by what stands about it {} refused, {} kept", own[0], own[1], new[0], new[1]);
        }
    }
}

/// Each crossing the room check answers otherwise: whose, between which floors, what stands in it, and the way round.
#[test]
#[ignore]
fn why() {
    for (world, file) in WORLDS {
        let im = exported(file);
        let ground = im.nodes["ground"];
        let gh = im.tree.handle(ground).unwrap();
        let boxes: Vec<(String, Id, Vec<Solid>)> = im.nodes.iter().filter_map(|(n, id)| {
            let h = im.tree.handle(*id)?;
            if h == gh { return None; }
            let sol = solids_under(&im.tree, h, gh).ok()?;
            (!sol.is_empty()).then(|| (format!("{} ({n})", def(&im, *id)), *id, sol))
        }).collect();
        for size in [Size::Small, Size::Standard, Size::Medium] {
            if world == "Eden" && size == Size::Medium { continue; }
            let (_, a, _) = read(&im, size, false);
            let (mut room, b, _) = read(&im, size, true);
            let infos: BTreeMap<Id, _> = room.links().into_iter().map(|l| (l.id, l)).collect();
            let r = size.radius_mm();
            if world == "Mars" && size == Size::Standard {
                let odd: std::collections::BTreeSet<u32> = b.iter().flat_map(|y| &y.links).filter(|l| l.kept.is_some() || l.blocked == Some("link-no-room")).filter_map(|l| infos.get(&l.id)).flat_map(|i| i.pieces).flatten().filter(|p| *p > 6000).collect();
                for y in &b { for l in &y.links {
                    let Some(i) = infos.get(&l.id) else { continue };
                    if !i.pieces.iter().flatten().any(|p| odd.contains(p)) { continue; }
                    let at = l.ends[0].as_ref().and_then(|e| y.place.point(e.middle()).ok()).map(|p| [p.x / 1000, p.y / 1000, p.z / 1000]);
                    println!("LINKS {:?} of {} pieces {:?} at {at:?} {} wide: {:?} kept {:?}", l.kind, def(&im, y.thing), i.pieces, l.width / 1000, l.blocked, l.kept.map(|k| k / 1000));
                } }
            }
            for (x, y) in a.iter().zip(&b) {
                for l in &x.links {
                    let m = y.link(l.id).unwrap();
                    if l.blocked == m.blocked && m.kept.is_none() { continue; }
                    let level = |id: Id| match im.tree.handle(id).and_then(|h| im.tree.node(h)).and_then(|n| n.fields().get(&F_LEVEL)) {
                        Some(Value::Uint(k)) => format!("level {k}"), _ => if id == ground { "the open ground".into() } else { "a floor".into() } };
                    let line: Vec<Vec3> = l.line.iter().map(|p| x.place.point(*p).unwrap()).collect();
                    let met: Vec<String> = boxes.iter().filter_map(|(n, _, sol)| {
                        let w = swept::worst(&line, sol, (r + 60) * 1000)?;
                        let c = swept::worst(&line, sol, r * 1000).map(|d| d / 1000);
                        Some(format!("{n} by {} (body alone {c:?})", w / 1000))
                    }).collect();
                    let spot = |k: usize| {
                        let e = l.ends[k].as_ref()?;
                        let at = if e.floor == ground { x.place.point(e.middle()).ok()? } else { e.middle() };
                        room.spot_near(e.floor, at, 300)
                    };
                    let (p, q) = (spot(0), spot(1));
                    let round = match (p, q) {
                        (Some(p), Some(q)) => match room.route(&im.tree, p, q, WALKER) { Ok(r) => format!("{} mm over {} links", r.length, r.hops.iter().filter(|h| !matches!(h, sim::routes::Hop::Patch { .. })).count()), Err(e) => format!("none: {}", e.name) },
                        _ => format!("no spot {:?}", [p.is_some(), q.is_some()]),
                    };
                    let mm: Vec<[i64; 3]> = line.iter().map(|p| [p.x / 1000, p.y / 1000, p.z / 1000]).collect();
                    println!("WHY {world} {size:?} {:?} of {} from {} to {}, {} wide, now {:?} kept {:?}, pieces {:?}: line {mm:?}; meets {met:?}; way with the check on: {round}",
                        l.kind, def(&im, x.thing), level(l.nodes[0]), level(l.nodes[1]), l.width / 1000, m.blocked, m.kept.map(|k| k / 1000), infos.get(&l.id).map(|i| i.pieces));
                }
            }
        }
    }
}
trait At { fn position_of(&self, p: replica::pose::Vec3) -> String; }
impl At for sim::ground::scene::Xform {
    fn position_of(&self, p: replica::pose::Vec3) -> String {
        let q = self.point(p).unwrap();
        format!("({}, {}, {})", q.x / 1000, q.y / 1000, q.z / 1000)
    }
}
fn part_of(t: &Town, node: Id, to: Value) -> Part {
    let e = Effect {
        envelope: Envelope { sequence: t.doors.next, at: 0, cause: Cause::World, actor: Actor::World, audience: Audience::Everyone, node },
        body: EffectBody::Changes(vec![ChangeRec { change: Change::Set { node, field: F_SOLIDS, to, by: None }, rest: Rest::new() }]),
        events: None,
        rest: Rest::new(),
    };
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(t.doors.header.hash().to_bytes())),
        (2, Value::Array(vec![e.to_value()])),
    ]))).unwrap();
    Part::read(&bytes).unwrap()
}
type Bb = [i64; 4];
fn bb(ps: impl Iterator<Item = [i64; 2]>, by: i64) -> Option<Bb> {
    ps.fold(None, |b: Option<Bb>, [x, z]| Some(b.map_or([x, z, x, z], |b| [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)])))
        .map(|b| [b[0] - by, b[1] - by, b[2] + by, b[3] + by])
}
fn meet(a: &Bb, b: &Bb) -> bool { a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3] }
fn def2(t: &Town, id: Id) -> String {
    match t.tree.handle(id).and_then(|h| t.tree.node(h)).and_then(|n| n.fields().get(&F_DEF)) { Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(), _ => "?".into() }
}
fn mid(v: &mut [u128]) -> (u128, u128) { v.sort(); (v[v.len() / 2], v[v.len() - 1]) }

#[test]
#[ignore]
fn edits() {
    println!("\nBYTES Basis {} Building {} Link {}", size_of::<sim::walk::town::Basis>(), size_of::<Building>(), size_of::<sim::links::Link>());
    for (world, file) in WORLDS {
        for medium in [false, true] {
            let mut towns = Vec::new();
            for room in [false, true] {
                let (t, _) = common::town_reading(exported(file), b"souls/m8498/1", room);
                let d = &t.doors;
                let doors = || Doors::new(d.header.clone(), d.rules.clone(), d.next);
                let mut best = [u128::MAX; 2];
                let mut last = None;
                for _ in 0..3 {
                    let t0 = Instant::now();
                    let mut u = Town::new_reading(t.tree.frozen(), t.ground, doors(), room).unwrap();
                    best[0] = best[0].min(t0.elapsed().as_millis());
                    if medium {
                        let t0 = Instant::now();
                        u.prepare_classes([Size::Medium]).unwrap();
                        best[1] = best[1].min(t0.elapsed().as_millis());
                    }
                    last = Some(u);
                }
                println!("START {world} room {room}: standard {} ms{}", best[0], if medium { format!(", the medium class besides {} ms", best[1]) } else { String::new() });
                towns.push(last.unwrap());
            }
            let on = &towns[1];
            let gh = on.tree.handle(on.ground).unwrap();
            let runs: Vec<Vec<Bb>> = on.buildings.iter().map(|b| {
                b.links.iter().filter(|l| l.kind != Kind::Doorway).filter_map(|l| {
                    bb(l.line.iter().map(|p| { let q = b.place.point(*p).unwrap(); [q.x, q.z] }), 450_000)
                }).collect()
            }).collect();
            println!("RUNS {world}: {} buildings, {} crossing boxes", runs.len(), runs.iter().map(Vec::len).sum::<usize>());
            let mut all = Vec::new();
            for &c in on.tree.children(gh).unwrap() {
                let n = on.tree.node(c).unwrap();
                let floors = on.tree.children(c).unwrap_or(&[]).iter().any(|&k| on.tree.node(k).is_some_and(|k| plain(k.kind().as_str()) == FLOOR));
                if floors || !n.fields().contains_key(&F_SOLIDS) { continue; }
                let Ok(sol) = solids_under(&on.tree, c, gh) else { continue };
                let Some(own) = bb(sol.iter().flat_map(|s| s.ring.iter().copied()), 0) else { continue };
                let by = runs.iter().filter(|r| r.iter().any(|r| meet(r, &own))).count();
                all.push((by, n.id()));
            }
            all.sort();
            let with = all.iter().filter(|a| a.0 > 0).count();
            println!("NEAR {world}: {} parts with boxes and no floor, {with} by a crossing of another thing, the most by {} things' crossings", all.len(), all.last().unwrap().0);
            let none: Vec<_> = all.iter().filter(|a| a.0 == 0).collect();
            let some: Vec<_> = all.iter().filter(|a| a.0 > 0).collect();
            let pick = |v: &[&(usize, Id)], n: usize| -> Vec<(usize, Id)> { let step = (v.len() / n).max(1); v.iter().rev().step_by(step).map(|a| **a).collect() };
            for (what, set) in [("by none", pick(&none, 30)), ("by some", pick(&some, 40))] {
                if set.is_empty() { continue; }
                let mut took: Vec<Vec<(u128, usize)>> = Vec::new();
                let mut hows: Vec<Vec<String>> = Vec::new();
                for t in &towns {
                    let basis = t.basis();
                    let mut each = Vec::new();
                    let mut how = Vec::new();
                    for (by, id) in &set {
                        let at = t.tree.handle(*id).unwrap();
                        let part = part_of(t, *id, t.tree.node(at).unwrap().fields()[&F_SOLIDS].clone());
                        let mut best = u128::MAX;
                        let mut read = String::new();
                        for _ in 0..2 {
                            let mut base = t.tree.frozen();
                            let t0 = Instant::now();
                            let r = Town::rebuild_on(&mut base, &t.doors.header, t.ground, &t.versions, &basis, &part).unwrap();
                            best = best.min(t0.elapsed().as_micros());
                            read = match &r.fresh { Fresh::Whole(_) => format!("all built, {:?}", r.why), Fresh::Squares(s, _, b) => format!("{} squares, {} things read", s.len(), b.len()), Fresh::Buildings(b) => format!("{} things read", b.len()) };
                            drop(r);
                        }
                        each.push((best, *by));
                        how.push(read);
                    }
                    took.push(each);
                    hows.push(how);
                }
                let mut slow: Vec<usize> = (0..set.len()).collect();
                slow.sort_by_key(|&k| std::cmp::Reverse(took[1][k].0));
                for &k in slow.iter().take(3) {
                    println!("SLOW {world} medium {medium} {what}: {}: check off {} us, {}; on {} us, {}", def2(on, set[k].1), took[0][k].0, hows[0][k], took[1][k].0, hows[1][k]);
                }
                let mut more: Vec<u128> = took[0].iter().zip(&took[1]).map(|(a, b)| b.0.saturating_sub(a.0)).collect();
                let (a, b) = (mid(&mut took[0].iter().map(|x| x.0).collect::<Vec<_>>()), mid(&mut took[1].iter().map(|x| x.0).collect::<Vec<_>>()));
                println!("EDIT {world} medium {medium}, {what}, {} edits: check off median {} us worst {}; on median {} worst {}; more by median {} worst {}", set.len(), a.0, a.1, b.0, b.1, mid(&mut more).0, more[more.len() - 1]);
            }
        }
    }
}
