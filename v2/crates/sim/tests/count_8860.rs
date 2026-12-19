//! #8860, the count (a measurement run by hand, not a check): over the template worlds, the things with a bare take
//! that some place to stand is within today's limit of, and for which no place a body of a class stands is within
//! its arm of the hold (`View::walk_end`, any walker of the class: an `Err` holds for every walker).

mod common;

use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::rules::json::{Value as Json, parse};
use sim::slots::hand_places::{across, arm, from_shoulder, grips_of};
use std::collections::BTreeMap;

fn entries(dir: &std::path::Path, out: &mut BTreeMap<String, Json>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            entries(&p, out);
        } else if p.extension().is_some_and(|x| x == "json")
            && let Ok(v) = parse(&std::fs::read_to_string(&p).unwrap())
            && let Some(k) = v.get("kind").and_then(Json::str)
        {
            let k = k.to_owned();
            out.insert(k, v);
        }
    }
}

/// Whether the entry has a form with a `take` step naming no move, no slot and nothing else to take.
fn bare_take(entry: &Json) -> bool {
    entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .any(|(_, f)| {
            f.get("steps")
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .any(|s| {
                    s.get("step").and_then(Json::str) == Some("take")
                        && s.get("move").is_none()
                        && s.get("slot").is_none()
                        && s.get("what").is_none()
                })
        })
}

fn half(entry: &Json) -> i64 {
    entry
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .and_then(Json::arr)
        .map_or(0, |b| {
            [b.first(), b.get(2)]
                .into_iter()
                .flatten()
                .filter_map(|v| match v {
                    Json::Int(n) => i64::try_from(*n).ok(),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
                * 500
        })
}

#[test]
#[ignore = "a measurement: needs the template worlds' exported facts"]
fn the_count() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    let mut kinds = BTreeMap::new();
    entries(
        &std::path::Path::new(root).join("content/kinds"),
        &mut kinds,
    );
    let builds = [
        ("standard", Build::STANDARD),
        (
            "small",
            Build {
                height_mm: 1_500,
                ..Build::STANDARD
            },
        ),
        (
            "medium",
            Build {
                size: Size::Medium,
                ..Build::STANDARD
            },
        ),
    ];
    for world in ["eden-2026", "mars-two", "littlemartians-two"] {
        let text = std::fs::read_to_string(format!("{root}/.local/count/{world}.facts.json"))
            .expect("the facts");
        let im = import_eden::load(&text).expect("loads");
        let ids: Vec<(String, replica::ids::Id)> =
            im.nodes.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let (mut t, _) = common::town_of(im, b"souls/count-8860/1");
        t.prepare_classes([Size::Medium]).expect("medium");
        // Each taken thing: its key, entry name, holds in its parent's frame, its parent, half size.
        let mut things = Vec::new();
        let mut by_entry: BTreeMap<String, usize> = BTreeMap::new();
        for (key, id) in &ids {
            let tree = &t.tree;
            let Some(n) = tree.handle(*id).and_then(|h| tree.node(h)) else {
                continue;
            };
            let name = import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned();
            let Some(entry) = kinds.get(&name) else {
                continue;
            };
            if !bare_take(entry) {
                continue;
            }
            let (Some(place), Some(parent)) = (n.place(), n.parent()) else {
                continue;
            };
            let slot = n
                .slot()
                .and_then(|s| sim::ground::scene::slot_point(tree, tree.handle(parent)?, s))
                .unwrap_or(Vec3::ZERO);
            let carry = |p: Vec3| {
                place
                    .orientation
                    .rotate(p)
                    .ok()?
                    .plus(place.position)
                    .ok()?
                    .plus(slot)
                    .ok()
            };
            let grips = grips_of(entry);
            let mut holds: Vec<Vec3> = grips.iter().filter_map(|g| carry(*g)).collect();
            if holds.is_empty() {
                holds.extend(carry(Vec3::ZERO));
            }
            *by_entry.entry(name.clone()).or_default() += 1;
            things.push((key.clone(), name, holds, parent, half(entry), grips.len()));
        }
        println!(
            "## {world}: {} things with a bare take, by entry: {by_entry:?}",
            things.len()
        );
        for (label, build) in builds {
            let (mut today, mut out, mut never) = (0, Vec::new(), 0);
            for (key, name, holds, parent, half, grips) in &things {
                // Where a body of the class stands, at the height of the ground there.
                let feet = |t: &sim::walk::town::Town, floor, to: Vec3| {
                    let frame = Frame {
                        node: floor,
                        slot: None,
                    };
                    (floor == t.ground)
                        .then(|| {
                            t.surfaces_for(build.size)?
                                .get(&floor)?
                                .place(common::id(1), frame, to, Quat::IDENTITY)
                                .ok()
                        })
                        .flatten()
                        .map_or(to, |b| b.pose.position)
                };
                // Today's limit: a place within 1.5 m and half the thing's size of its place, across the ground.
                let wide = {
                    let view = t.view_for_size(build.size).expect("the class");
                    view.walk_end(*parent, holds[0], 1_500_000 + half, None, None, None, None)
                        .ok()
                };
                let Some((wide_floor, wide_to)) = wide else {
                    never += 1;
                    continue;
                };
                today += 1;
                let mut best: Option<(i64, i64)> = None;
                let mut reached = false;
                for h in holds {
                    let Some((floor, q, _)) = t
                        .view_for_size(build.size)
                        .expect("the class")
                        .on_floor(*parent, *h)
                    else {
                        continue;
                    };
                    // The height a body stands at near it: where today's walk ends, then where the arm's ends.
                    let mut y = feet(&t, wide_floor, wide_to).y;
                    for _ in 0..2 {
                        let Some(far) = across(q.y - y, build) else {
                            break;
                        };
                        let end = {
                            let view = t.view_for_size(build.size).expect("the class");
                            view.walk_end(*parent, *h, far, None, None, None, None)
                        };
                        let Ok((end_floor, to)) = end else {
                            break;
                        };
                        if end_floor != floor {
                            break;
                        }
                        let at = feet(&t, end_floor, to);
                        let gap = from_shoulder(at, q, build);
                        if best.is_none_or(|(g, _)| gap < g) {
                            best = Some((gap, q.y - at.y));
                        }
                        if gap <= arm(build) {
                            reached = true;
                            break;
                        }
                        y = at.y;
                    }
                    if reached {
                        break;
                    }
                }
                if !reached {
                    let at = feet(&t, wide_floor, wide_to);
                    let q = t
                        .view_for_size(build.size)
                        .expect("the class")
                        .on_floor(*parent, holds[0])
                        .map(|(_, q, _)| q);
                    out.push(format!(
                        "{key} {name} grips={grips} hold_up_mm={:?} nearest_today_mm={:?} best_shoulder_gap_mm={:?}",
                        q.map(|q| (q.y - at.y) / 1000),
                        q.map(|q| sim::reach::flat([at.x, at.z], [q.x, q.z]) / 1000),
                        best.map(|(g, _)| g / 1000),
                    ));
                }
            }
            println!(
                "### {world} {label}: takeable today {today}, no place within today's limit {never}, of the \
                 takeable out of the arm from every place: {}",
                out.len()
            );
            for row in &out {
                println!("  - {row}");
            }
        }
    }
}
