//! Trial only, never merged: how near bodies came to each other and to loads held still, from the logs of kept worlds.
#![allow(clippy::disallowed_methods, clippy::type_complexity)]
use replica::effects::{Header, Part};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::Vec3;
use sim::activity::carry::grips::{F_GRIPS, Holds};
use std::collections::{BTreeMap, BTreeSet};
use worldd::answers;

#[derive(Clone, Copy)]
struct At {
    frame: Id,
    p: Vec3,
    seated: bool,
    moved: i64,
}

fn d2(a: Vec3, b: Vec3) -> f64 {
    ((a.x - b.x) as f64).hypot((a.z - b.z) as f64) / 1000.0
}

/// From `p` to the line between `a` and `b` on the plan, mm.
fn to_line(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let (ux, uz) = ((b.x - a.x) as f64, (b.z - a.z) as f64);
    let (vx, vz) = ((p.x - a.x) as f64, (p.z - a.z) as f64);
    let l = ux * ux + uz * uz;
    let t = if l > 0.0 { ((vx * ux + vz * uz) / l).clamp(0.0, 1.0) } else { 0.0 };
    (vx - t * ux).hypot(vz - t * uz) / 1000.0
}

#[test]
#[ignore]
fn near() {
    for dir in std::env::var("NEAR_DIRS").unwrap().split(' ') {
        let dir = std::path::Path::new(dir);
        let header = Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
        // The oldest checkpoint, so that as much of the run as can be is read.
        let own = std::env::temp_dir().join(format!("near-probe-{}", std::process::id()));
        std::fs::create_dir_all(&own).unwrap();
        let mut kept: Vec<_> = std::fs::read_dir(dir.join("checkpoints")).unwrap().map(|e| e.unwrap().path()).collect();
        kept.sort();
        let copy = own.join(kept[0].file_name().unwrap());
        std::fs::copy(&kept[0], &copy).unwrap();
        let r = sim::checkpoint::restore(&own).unwrap().unwrap();
        std::fs::remove_file(&copy).unwrap();
        let record = r.root.record;
        let mut now = replica::apply::Replica::restored(header, r.tree, r.root.version.sequence);
        let found = sim::log::look(&dir.join("log")).unwrap();
        let mut at: BTreeMap<Id, At> = BTreeMap::new();
        let mut crews: Vec<(Id, Vec<Id>)> = Vec::new();
        let (mut first, mut last, mut looked) = (None, 0, i64::MIN);
        let mut rest: BTreeSet<(Id, Id)> = BTreeSet::new();
        let (mut walk, mut walking, mut metres) = ([0u64; 3], 0u64, 0.0);
        let (mut by_load, mut near_load) = ([0u64; 4], 0u64);
        let (mut nearest, mut nearest_load) = (f64::MAX, f64::MAX);
        let mut passers: BTreeSet<(Id, Id)> = BTreeSet::new();
        for bytes in found.after(record) {
            if sim::recorder::is_input(bytes) {
                continue;
            }
            let part = Part::read(bytes).unwrap();
            now.apply(&part).unwrap();
            let Some(Value::Uint(t)) = part.rest.get(&answers::TICK) else { continue };
            let t = *t as i64;
            first.get_or_insert(t);
            last = t;
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    let was = at.get(&b).copied();
                    let same = was.is_some_and(|w| w.frame == pose.frame.node && w.p == pose.position);
                    if let Some(w) = was.filter(|w| w.frame == pose.frame.node && !same) {
                        metres += d2(w.p, pose.position) / 1000.0;
                    }
                    let moved = if same { was.unwrap().moved } else { t };
                    at.insert(b, At { frame: pose.frame.node, p: pose.position, seated: pose.frame.slot.is_some(), moved });
                }
            }
            if t - looked >= 10 {
                looked = t;
                let nodes = now.tree().to_state().nodes;
                crews = (nodes.iter())
                    .filter_map(|(id, n)| Some((*id, Holds::read(n.fields.get(&F_GRIPS)?)?)))
                    .map(|(id, h)| (id, h.holds.iter().map(|x| x.body).collect()))
                    .collect();
            }
            let all: Vec<(&Id, &At)> = at.iter().filter(|(_, a)| !a.seated).collect();
            for (i, (a, x)) in all.iter().enumerate() {
                walking += u64::from(x.moved == t);
                for (b, y) in &all[i + 1..] {
                    if x.frame != y.frame || (x.p.y - y.p.y).abs() > 500_000 {
                        continue;
                    }
                    let d = d2(x.p, y.p);
                    if d < 540.0 && t - x.moved >= 20 && t - y.moved >= 20 {
                        rest.insert((**a, **b));
                    }
                    if x.moved == t || y.moved == t {
                        nearest = nearest.min(d);
                        for (k, mm) in [300.0, 420.0, 540.0].iter().enumerate() {
                            walk[k] += u64::from(d < *mm);
                        }
                    }
                }
            }
            for (crew, of) in &crews {
                let held: Vec<&At> = of.iter().filter_map(|b| at.get(b)).collect();
                if held.is_empty() || held.len() != of.len() || held.iter().any(|h| t - h.moved < 20 || h.seated) {
                    continue;
                }
                let (a, b) = (held[0], held[held.len() - 1]);
                for (id, x) in &all {
                    if of.contains(id) || x.moved != t || x.frame != a.frame || (x.p.y - a.p.y).abs() > 1_000_000 {
                        continue;
                    }
                    let d = to_line(x.p, a.p, b.p);
                    if d < 3000.0 {
                        near_load += 1;
                        passers.insert((*crew, **id));
                        nearest_load = nearest_load.min(d);
                    }
                    for (k, mm) in [300.0, 420.0, 540.0, 800.0].iter().enumerate() {
                        by_load[k] += u64::from(d < *mm);
                    }
                }
            }
        }
        println!(
            "near-probe {}: ticks {:?} to {last}; {} bodies, {walking} steps walked, {metres:.0} m; \
             at rest under 540 mm: {} pairs; pair-steps with one walking under 300/420/540 mm: {walk:?}, nearest {nearest:.0} mm; \
             walkers within 3 m of a load held still: {near_load} steps ({} walker and crew), under 300/420/540/800 mm of it: {by_load:?}, nearest {nearest_load:.0} mm",
            dir.display(), first, at.len(), rest.len(), passers.len()
        );
        std::fs::remove_dir(&own).unwrap();
    }
}
