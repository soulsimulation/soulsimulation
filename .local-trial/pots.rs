//! Trial only (#9127): a pot in the middle of each crossing of Eden and Mars that is wide enough for two standard bodies
//! side by side (1.36 m), on its upper side, on its lower side and on its edge: does the whole-body check refuse the
//! crossing, though a body has room beside the pot? By sort of crossing.
#![allow(clippy::all, clippy::disallowed_methods, dead_code)]
mod common;

use common::yard::moved_all;
use import_eden::{F_DEF, F_SOLIDS};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use sim::edit::safety::{Known, Who, guard_kept_classes};
use sim::links::{Building, Kind, Link};
use sim::routes::ALL;
use sim::walk::town::{Fresh, Rebuilt, Town};
use sim::walk::water::WALKER;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

fn def(t: &Town, id: Id) -> String {
    match t
        .tree
        .handle(id)
        .and_then(|h| t.tree.node(h))
        .and_then(|n| n.fields().get(&F_DEF))
    {
        Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
        _ => "?".into(),
    }
}

/// The half sizes and the top of a thing's boxes, mm, the largest of each.
fn size_of(t: &Town, id: Id) -> Option<[i64; 3]> {
    let n = t.tree.node(t.tree.handle(id)?)?;
    let Some(Value::Array(rows)) = n.fields().get(&F_SOLIDS) else {
        return None;
    };
    let int = |v: &Value| match v {
        Value::Uint(v) => *v as i64,
        Value::Nint(v) => -1 - *v as i64,
        _ => 0,
    };
    let mut out = [0; 3];
    for r in rows {
        let Value::Array(r) = r else { return None };
        let at = |k: usize| r.get(k).map_or(0, int);
        out[0] = out[0].max(at(0).abs() + at(2));
        out[1] = out[1].max(at(1).abs() + at(3));
        out[2] = out[2].max(at(6));
    }
    (!rows.is_empty()).then_some(out)
}

/// The thing nearest to a pot 0.4 m wide that can be moved: nothing on it, in no slot, 0.2 m high or more.
fn pot(t: &Town) -> Option<(Id, [i64; 3])> {
    let mut best: Option<(i64, Id, [i64; 3])> = None;
    let mut stack = vec![t.tree.root()];
    while let Some(h) = stack.pop() {
        let kids = t.tree.children(h).unwrap_or(&[]);
        stack.extend(kids.iter().copied());
        let Some(n) = t.tree.node(h) else { continue };
        if !kids.is_empty() || n.slot().is_some() || n.place().is_none() {
            continue;
        }
        let Some([x, z, y]) = size_of(t, n.id()) else {
            continue;
        };
        if x < 100 || z < 100 || y < 200 {
            continue;
        }
        let off = (x - 200).abs() + (z - 200).abs();
        if best.is_none_or(|b| (off, n.id()) < (b.0, b.1)) {
            best = Some((off, n.id(), [x, z, y]));
        }
    }
    best.map(|(_, id, s)| (id, s))
}

/// Up to three places to stand on each floor, for the standard body.
fn spots(t: &Town) -> BTreeMap<Id, Vec<[i64; 3]>> {
    let mut by: BTreeMap<Id, Vec<[i64; 3]>> = BTreeMap::new();
    for q in 0..t.map.counts().0 as u32 {
        let at = t.map.patch_of(q);
        if at.square.is_some() || t.map.water_of(q).is_some() {
            continue;
        }
        let here = by.entry(at.node).or_default();
        if here.len() < 3
            && let Some(p) = t.map.standing(q).into_iter().next()
        {
            here.push(p);
        }
    }
    by
}

/// Bodies on `floors`: one that climbs and one that only walks at each place.
fn bodies(spots: &BTreeMap<Id, Vec<[i64; 3]>>, floors: &BTreeSet<Id>) -> Vec<Who> {
    let mut out = Vec::new();
    for f in floors {
        for p in spots.get(f).into_iter().flatten() {
            for has in [ALL, WALKER] {
                let k = out.len() as u64;
                out.push(Who {
                    soul: common::id(100_000 + k),
                    body: common::id(500_000 + k),
                    pose: Pose {
                        frame: Frame {
                            node: *f,
                            slot: None,
                        },
                        position: Vec3::new(p[0] * 1000, p[1] * 1000, p[2] * 1000),
                        orientation: Quat::IDENTITY,
                        support: Support::Surface {
                            surface: *f,
                            height: 0,
                        },
                    },
                    has,
                    crossing: None,
                    rise: None,
                    held_at: None,
                });
            }
        }
    }
    out
}

/// The crossing `id` of `thing` as the edit leaves it; the outer none when its thing was not read again.
fn after(r: &Rebuilt, thing: Id, id: Id) -> Option<Option<&Link>> {
    let b: &Building = match &r.fresh {
        Fresh::Whole(a) => a.2.iter().find(|b| b.thing == thing)?,
        Fresh::Squares(_, _, bs) | Fresh::Buildings(bs) => {
            bs.iter().map(|(b, _)| b).find(|b| b.thing == thing)?
        }
    };
    Some(b.links.iter().find(|l| l.id == id))
}

fn flat(a: Vec3, b: Vec3) -> f64 {
    let (x, z) = ((a.x - b.x) as f64, (a.z - b.z) as f64);
    (x * x + z * z).sqrt()
}

/// Where a pot of `half` µm is put: a name, the node it stands on and where there. On a step: on the edge, and with its
/// near face 1, 15 and 30 cm past the edge on either side. On a flight: at either end and half way up.
fn places(t: &Town, b: &Building, l: &Link, half: i64) -> Vec<(String, Id, Vec3)> {
    let (Some(e), Some(f)) = (l.ends[0], l.ends[1]) else {
        return Vec::new();
    };
    let own = [l.line[0], l.line[l.line.len() - 1]];
    let upper = usize::from(own[1].y > own[0].y);
    let mut out = Vec::new();
    for (k, end) in [e, f].into_iter().enumerate() {
        let here = |p: Vec3| {
            if end.floor == t.ground {
                b.place.point(p).expect("a point")
            } else {
                p
            }
        };
        let (a, o) = (here(own[k]), here(own[1 - k]));
        let len = flat(a, o).max(1.0);
        let (ux, uz) = ((a.x - o.x) as f64 / len, (a.z - o.z) as f64 / len);
        let side = if k == upper { "upper" } else { "lower" };
        let mm = |v: f64| (v / 1000.0).round() as i64 * 1000;
        if l.kind != Kind::Step {
            out.push((format!("{side} end"), end.floor, a));
            if k == 0 {
                let m = l.line[l.line.len() / 2];
                let p = l.line[l.line.len() / 2 - 1];
                let mid = Vec3::new((m.x + p.x) / 2, (m.y + p.y) / 2, (m.z + p.z) / 2);
                out.push(("half way".into(), end.floor, here(mid)));
            }
            continue;
        }
        let (x, z) = ((a.x + o.x) as f64 / 2.0, (a.z + o.z) as f64 / 2.0);
        let mut put = |name: String, d: f64| {
            out.push((
                name,
                end.floor,
                Vec3::new(mm(x + ux * d), a.y, mm(z + uz * d)),
            ));
        };
        if k == upper {
            put("on the edge".into(), 0.0);
        }
        for past in [10i64, 150, 300] {
            put(format!("{side} {past} mm"), (half + past * 1000) as f64);
        }
    }
    out
}

#[derive(Default)]
struct Sums {
    all: usize,
    lane: usize,
    /// No room at one place or more; the same though a lane is free; and those where somebody is refused for it.
    no_room: usize,
    no_room_lane: usize,
    cut: usize,
    cut_lane: usize,
    at: BTreeMap<String, usize>,
}

fn pots(world: &str, off: &Town, on: &Town, most: Duration) {
    let known = [Known::of(off), Known::of(on)];
    let spots = spots(on);
    let Some((pot, [x, z, y])) = pot(on) else {
        println!("POTS {world}: nothing the size of a pot");
        return;
    };
    let half = x.max(z) * 1000;
    println!(
        "POTS {world}: the pot is a {} {x} x {z} mm half, {y} mm high",
        def(on, pot)
    );
    let mut sums: BTreeMap<&str, Sums> = BTreeMap::new();
    let start = Instant::now();
    let mut left = 0;
    for b in &on.buildings {
        for l in &b.links {
            let (true, [Some(e), Some(f)]) = (
                l.blocked.is_none() && l.kept.is_none() && l.line.len() > 1,
                &l.ends,
            ) else {
                continue;
            };
            let span = flat(e.a, e.b).min(flat(f.a, f.b)) as i64;
            let (sort, wide) = match l.kind {
                Kind::Stairs | Kind::Ramp => ("a flight", l.width),
                Kind::Step if l.nodes[0] == l.nodes[1] => ("a step within a floor", span),
                Kind::Step if l.nodes.contains(&on.ground) => ("a step to the ground", span),
                Kind::Step => ("a step between two floors", span),
                _ => continue,
            };
            if wide < 1_360_000 {
                continue;
            }
            if start.elapsed() > most {
                left += 1;
                continue;
            }
            // A step's span is where a body's middle can be; a flight's width is wall to wall.
            let lane = if l.kind == Kind::Step {
                span / 2 - half - 340_000
            } else {
                wide / 2 - half - 680_000
            };
            let mut floors: BTreeSet<Id> = b.floors.keys().copied().collect();
            floors.extend([e.floor, f.floor]);
            floors.remove(&on.ground);
            let who = bodies(&spots, &floors);
            let s = sums.entry(sort).or_default();
            s.all += 1;
            s.lane += usize::from(lane > 0);
            let (mut bad, mut cut) = (false, false);
            let mut said = Vec::new();
            for (name, node, at) in places(on, b, l, half) {
                let to = Pose {
                    frame: Frame { node, slot: None },
                    position: at,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: node,
                        height: 0,
                    },
                };
                let judge = |t: &Town, k: &Known| {
                    let p = moved_all(t, &[(pot, to)]);
                    guard_kept_classes(&t.tree, &t.doors.header, &p, k, [])
                        .map(|(g, _, r)| (g.judge(&who).len(), r))
                };
                let (n, r) = match judge(on, &known[1]) {
                    Ok(v) => v,
                    Err(e) => {
                        said.push(format!("{name}: not judged, {e}"));
                        continue;
                    }
                };
                let how = match after(&r, b.thing, l.id) {
                    None => "not read again".to_owned(),
                    Some(None) => "GONE".to_owned(),
                    Some(Some(a)) => match (a.blocked, a.kept) {
                        (Some(why), _) => format!("BLOCKED {why}"),
                        (None, Some(d)) => format!("NO ROOM by {} mm, a last way", d / 1000),
                        _ if a.line == l.line => "as it was".to_owned(),
                        _ => {
                            let d = flat(a.line[0], l.line[0])
                                .max(flat(a.line[a.line.len() - 1], l.line[l.line.len() - 1]));
                            format!("beside it, {} mm over", d as i64 / 1000)
                        }
                    },
                };
                let refused = how.chars().next().is_some_and(|c| c.is_uppercase());
                let without = if n > 0 {
                    judge(off, &known[0]).map_or(0, |v| v.0)
                } else {
                    0
                };
                if refused {
                    bad = true;
                    *s.at.entry(name.clone()).or_default() += 1;
                }
                cut |= n > 0 && without == 0;
                let bodies = if n > 0 {
                    format!(
                        " ({n} of {} cut off, {without} without the check)",
                        who.len()
                    )
                } else {
                    String::new()
                };
                said.push(format!("{name}: {how}{bodies}"));
            }
            s.no_room += usize::from(bad);
            s.no_room_lane += usize::from(bad && lane > 0);
            s.cut += usize::from(cut);
            s.cut_lane += usize::from(cut && lane > 0);
            println!(
                "POT {world} {sort} of {}, {} mm wide, {} mm to spare beside: {}",
                def(on, b.thing),
                wide / 1000,
                lane / 1000,
                said.join("; ")
            );
        }
    }
    for (sort, s) in &sums {
        println!(
            "POTSUM {world} {sort}: {} wide ones, {} with a lane beside; no room at one place or more {} (with a lane {}); \
             somebody cut off by the check alone {} (with a lane {}); by place {:?}",
            s.all, s.lane, s.no_room, s.no_room_lane, s.cut, s.cut_lane, s.at
        );
    }
    println!(
        "POTSUM {world}: {left} not asked, {:.0} s",
        start.elapsed().as_secs_f64()
    );
}

#[test]
#[ignore = "trial only"]
fn pots_in_the_way() {
    let mut failed = false;
    for world in ["mars-two", "eden-2026"] {
        let path = format!(
            "{}/../../../.local/import-eden/{world}.facts.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let open = |room| {
            let im = import_eden::load(&text).unwrap();
            common::town_reading(im, b"souls/pots/1", room).0
        };
        let (off, on) = (open(false), open(true));
        failed |= catch_unwind(AssertUnwindSafe(|| {
            pots(world, &off, &on, Duration::from_secs(900))
        }))
        .is_err();
    }
    assert!(!failed);
}
